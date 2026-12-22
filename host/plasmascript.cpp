// SPDX-License-Identifier: GPL-3.0-or-later

#include "plasmascript.h"

#include <KConfig>
#include <KConfigGroup>

#include <QFileInfo>
#include <QJSEngine>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>

#include <algorithm>
#include <condition_variable>
#include <mutex>
#include <thread>

using namespace Qt::StringLiterals;

namespace
{
// every containment and applet, as { id, group, plugin, ... , config }
constexpr auto prelude = R"js(
(function (state) {
    "use strict"
    const changes = [], printed = []
    const refuse = what => { throw new Error(what + " is not possible in Raye Desktop") }
    const groupOf = (root, path) => {
        let g = root
        for (const name of path)
            g = (g && g.groups && g.groups[name]) || null
        return g || { keys: {}, groups: {} }
    }
    function configured(it, path) {
        let group = []
        Object.defineProperty(it, "currentConfigGroup", {
            get: () => group.slice(),
            set: v => { group = (Array.isArray(v) ? v : [v]).map(String).filter(n => n !== "") }
        })
        const here = () => groupOf(state.root, path.concat(group))
        Object.defineProperty(it, "configKeys", { get: () => Object.keys(here().keys) })
        it.readConfig = (key, other) => {
            const v = here().keys[key]
            if (v === undefined)
                return other === undefined ? "" : other
            if (typeof other === "boolean")
                return v === "true"
            if (typeof other === "number")
                return isNaN(Number(v)) ? other : Number(v)
            return v
        }
        it.writeConfig = (key, value) => {
            const list = Array.isArray(value)
            changes.push({ group: path.concat(group), key: String(key), value: list ? value.map(String) : String(value) })
            let g = state.root
            for (const name of path.concat(group))
                g = g.groups[name] = g.groups[name] || { keys: {}, groups: {} }
            g.keys[key] = list ? value.map(String).join(",") : String(value)
        }
        it.reloadConfig = () => {}
        return it
    }
    function widget(c, id) {
        const path = ["Containments", c, "Applets", id]
        const it = configured({ id: Number(id), type: groupOf(state.root, path).keys.plugin || "",
                                geometry: { x: 0, y: 0, width: 0, height: 0 } }, path)
        it.remove = () => refuse("Removing a part of the taskbar")
        return it
    }
    function containment(id) {
        const path = ["Containments", id]
        const g = groupOf(state.root, path)
        const it = configured({ id: Number(id), type: g.keys.plugin || "", screen: Number(g.keys.lastScreen || 0) }, path)
        it.widgets = type => Object.keys((g.groups.Applets || { groups: {} }).groups)
            .filter(w => !isNaN(Number(w))).map(w => widget(id, w)).filter(w => type === undefined || w.type === type)
        it.addWidget = () => refuse("Adding a part to the taskbar")
        it.remove = () => refuse("Removing a taskbar")
        return it
    }
    const ids = () => Object.keys(groupOf(state.root, ["Containments"]).groups).filter(i => !isNaN(Number(i)))
        .sort((a, b) => a - b)
    const keysOf = id => groupOf(state.root, ["Containments", id]).keys
    const all = {
        print: (...words) => { printed.push(words.join(" ")) },
        desktops: () => ids().filter(i => (keysOf(i).formfactor || "0") === "0" && keysOf(i).wallpaperplugin !== undefined
                                          && keysOf(i).plugin !== "org.kde.plasma.systemtray").map(id => {
            const d = containment(id)
            Object.defineProperty(d, "wallpaperPlugin", {
                get: () => keysOf(id).wallpaperplugin,
                set: v => {
                    const group = d.currentConfigGroup
                    d.currentConfigGroup = []
                    d.writeConfig("wallpaperplugin", v)
                    d.currentConfigGroup = group
                }
            })
            return d
        }),
        panels: () => ids().filter(i => keysOf(i).plugin === "org.kde.panel" || keysOf(i).plugin === "org.kde.plasma.panel").map(id => {
            const p = containment(id)
            const known = {
                location: v => ["bottom", "top", "left", "right"].includes(v),
                hiding: v => ["none", "autohide"].includes(v),
                height: v => Number.isInteger(v) && v >= 40 && v <= 72
            }
            for (const key in known)
                Object.defineProperty(p, key, {
                    get: () => state.taskbar[key],
                    set: v => { known[key](v) ? state.taskbar[key] = v : refuse("A taskbar with " + key + " " + v) }
                })
            return p
        }),
    }
    all.desktopById = id => all.desktops().find(d => d.id === Number(id))
    all.panelById = id => all.panels().find(p => p.id === Number(id))
    return { all, done: () => JSON.stringify({ changes, taskbar: state.taskbar, printed: printed.join("\n") }) }
})
)js";

QJsonObject read(const KConfigGroup &group, int depth = 0)
{
    QJsonObject keys, groups;
    const QMap<QString, QString> entries = group.entryMap();
    for (auto it = entries.cbegin(); it != entries.cend(); ++it)
        keys.insert(it.key(), it.value());
    if (depth < 8) {
        const QStringList names = group.groupList();
        for (const QString &name : names)
            groups.insert(name, read(group.group(name), depth + 1));
    }
    return {{u"keys"_s, keys}, {u"groups"_s, groups}};
}

// ends a script that never does, from outside its thread
class Watchdog
{
public:
    Watchdog(QJSEngine &engine, int milliseconds)
        : m_thread([this, &engine, milliseconds] {
            std::unique_lock lock(m_mutex);
            if (!m_end.wait_for(lock, std::chrono::milliseconds(milliseconds), [this] { return m_done; }))
                engine.setInterrupted(true);
        })
    {
    }
    ~Watchdog()
    {
        {
            const std::lock_guard lock(m_mutex);
            m_done = true;
        }
        m_end.notify_one();
        m_thread.join();
    }

private:
    std::mutex m_mutex;
    std::condition_variable m_end;
    bool m_done = false;
    std::thread m_thread; // last: it uses the others
};

bool holdsDesktop(const QString &file)
{
    if (!QFileInfo::exists(file))
        return false;
    const KConfig config(file, KConfig::SimpleConfig);
    const KConfigGroup containments = config.group(u"Containments"_s);
    const QStringList ids = containments.groupList();
    return std::any_of(ids.begin(), ids.end(), [&](const QString &id) { return containments.group(id).hasKey("wallpaperplugin"); });
}
}

PlasmaScript::Result PlasmaScript::run(const QString &script, const QString &appletsrc, const Taskbar &taskbar, int milliseconds)
{
    KConfig config(appletsrc, KConfig::SimpleConfig);
    QJsonObject containments = read(config.group(u"Containments"_s));
    QJsonObject root{{u"keys"_s, QJsonObject()}, {u"groups"_s, QJsonObject{{u"Containments"_s, containments}}}};
    const QJsonObject state{{u"root"_s, root},
                            {u"taskbar"_s, QJsonObject{{u"location"_s, taskbar.location}, {u"hiding"_s, taskbar.hiding}, {u"height"_s, taskbar.height}}}};

    QJSEngine engine;
    const QJSValue made = engine.evaluate(QString::fromLatin1(prelude)).call({engine.toScriptValue(state)});
    if (made.isError())
        return {false, made.toString(), taskbar};
    const QJSValue all = made.property(u"all"_s);
    for (const auto &name : {u"print"_s, u"desktops"_s, u"panels"_s, u"desktopById"_s, u"panelById"_s})
        engine.globalObject().setProperty(name, all.property(name));

    QJSValue answer;
    {
        const Watchdog watchdog(engine, milliseconds);
        answer = engine.evaluate(script, u"script"_s);
    }
    if (engine.isInterrupted())
        return {false, u"the script took too long"_s, taskbar};
    if (answer.isError())
        return {false, answer.toString(), taskbar};

    const QJsonObject result = QJsonDocument::fromJson(made.property(u"done"_s).call().toString().toUtf8()).object();
    const QJsonArray changes = result[u"changes"_s].toArray();
    for (const QJsonValue &change : changes) {
        const QJsonArray path = change[u"group"_s].toArray();
        KConfigGroup group = config.group(path.at(0).toString());
        for (int i = 1; i < path.size(); ++i)
            group = group.group(path.at(i).toString());
        const QJsonValue value = change[u"value"_s];
        const QString key = change[u"key"_s].toString();
        if (value.isArray())
            group.writeEntry(key, value.toVariant().toStringList());
        else
            group.writeEntry(key, value.toString());
    }
    if (!changes.isEmpty() && !config.sync())
        return {false, u"the settings could not be written"_s, taskbar};
    const QJsonObject bar = result[u"taskbar"_s].toObject();
    return {true, result[u"printed"_s].toString(),
            {bar[u"location"_s].toString(), bar[u"hiding"_s].toString(), bar[u"height"_s].toInt()}};
}

QString PlasmaScript::settingsFile(const QString &configFolder, bool make)
{
    const QString plasma = configFolder + u"/plasma-org.kde.plasma.desktop-appletsrc"_s;
    if (holdsDesktop(plasma))
        return plasma;
    const QString own = configFolder + u"/raye/desktop-background"_s;
    if (!holdsDesktop(own)) {
        if (!make)
            return {};
        KConfig config(own, KConfig::SimpleConfig);
        KConfigGroup desktop = config.group(u"Containments"_s).group(u"1"_s);
        desktop.writeEntry("formfactor", 0);
        desktop.writeEntry("lastScreen", 0);
        desktop.writeEntry("wallpaperplugin", "org.kde.image");
        // Settings looks for Raye's taskbar in a panel
        KConfigGroup panel = config.group(u"Containments"_s).group(u"2"_s);
        panel.writeEntry("formfactor", 2);
        panel.writeEntry("lastScreen", 0);
        panel.writeEntry("plugin", "org.kde.panel");
        int id = 3;
        for (const char *applet : {"org.raye.start", "org.raye.taskbar", "org.kde.plasma.systemtray", "org.raye.quicksettings", "org.raye.clock"})
            panel.group(u"Applets"_s).group(QString::number(id++)).writeEntry("plugin", applet);
        config.sync();
    }
    return own;
}
