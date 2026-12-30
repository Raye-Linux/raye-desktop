// SPDX-License-Identifier: GPL-3.0-or-later

#include "devices.h"

#include "appinfo.h"

#include <KConfigGroup>
#include <KFormat>
#include <KLocalizedString>
#include <KSharedConfig>

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QJsonDocument>
#include <QUrl>

#include <algorithm>

using namespace Qt::StringLiterals;

namespace
{
const QString s_service = u"org.freedesktop.Notifications"_s;
const QString s_path = u"/org/freedesktop/Notifications"_s;

// The words are those of raye-shell's drives applet, for its translations.
QString words(const char *context, const char *text)
{
    return ki18ndc("raye_shell_devices", context, text).toString();
}
QString words(const char *context, const char *text, const QString &with)
{
    return ki18ndc("raye_shell_devices", context, text).subs(with).toString();
}

QString kindName(const QString &kind)
{
    if (kind == "usbDrive"_L1)
        return words("@info a kind of device", "USB drive");
    if (kind == "memoryCard"_L1)
        return words("@info a kind of device", "Memory card");
    if (kind == "disc"_L1)
        return words("@info a kind of device", "Disc");
    return words("@info a kind of device", "Removable drive");
}

QString busyTitle(const QString &kind)
{
    if (kind == "usbDrive"_L1)
        return words("@title notification", "Problem ejecting USB device");
    if (kind == "memoryCard"_L1)
        return words("@title notification", "Problem ejecting memory card");
    if (kind == "disc"_L1)
        return words("@title notification", "Problem ejecting disc");
    return words("@title notification", "Problem ejecting device");
}

QString sizeText(const QJsonValue &size)
{
    return KFormat().formatByteSize(size.toDouble(), 1, KFormat::MetricBinaryDialect);
}

QString nameOf(const QJsonObject &volume)
{
    const QString name = volume["name"_L1].toString();
    return name.isEmpty() ? sizeText(volume["size"_L1]) : name;
}

QString deviceName(const QJsonObject &device)
{
    return nameOf(device["volumes"_L1].toArray().first().toObject());
}
}

Devices::Devices(QObject *parent)
    : QObject(parent)
{
}

Devices::~Devices()
{
    raye_drives_close(m_drives);
}

void Devices::start()
{
    if (m_drives)
        return;
    QDBusConnection bus = QDBusConnection::sessionBus();
    bus.connect(s_service, s_path, s_service, u"ActionInvoked"_s, this, SLOT(answered(uint,QString)));
    bus.connect(s_service, s_path, s_service, u"NotificationClosed"_s, this, SLOT(closed(uint)));
    m_drives = raye_drives_open(
        [](void *context) {
            auto *self = static_cast<Devices *>(context);
            if (!self->m_pending.exchange(true))
                QMetaObject::invokeMethod(self, &Devices::refresh, Qt::QueuedConnection);
        },
        this);
}

void Devices::refresh()
{
    m_pending = false;
    char *text = raye_drives_state(m_drives);
    const QJsonObject state = QJsonDocument::fromJson(QByteArray(text)).object();
    raye_core_free(text);
    m_devices = state["devices"_L1].toArray();
    Q_EMIT changed();

    if (std::exchange(m_first, false)) {
        // there since before the sign-in: no toast, but ready in Files
        for (const QJsonValue &device : std::as_const(m_devices)) {
            for (const QJsonValue &volume : device["volumes"_L1].toArray())
                raye_drives_ask(m_drives, 0, volume["id"_L1].toString().toUtf8().constData());
        }
    }
    for (const QJsonValue &value : state["news"_L1].toArray()) {
        const QJsonObject news = value.toObject();
        const QString what = news["what"_L1].toString();
        const QJsonObject device = news["device"_L1].toObject();
        if (what == "plugged"_L1) {
            plugged(device);
        } else if (what == "open"_L1) {
            Q_EMIT opened(QUrl::fromLocalFile(news["path"_L1].toString()));
        } else if (what == "safe"_L1) {
            notify(words("@title notification", "Safe to remove hardware"),
                   words("@info notification", "The '%1' device can now be safely removed from the computer.", deviceName(device)));
        } else if (what == "busy"_L1) {
            QString body = words("@info notification",
                                 "This device is currently in use. Close any programs or windows that might be using the device, and then try again.");
            QStringList programs;
            for (const QJsonValue &program : news["programs"_L1].toArray()) {
                const QString command = program.toString();
                const QString name = AppInfo::find(command).value(u"name"_s).toString();
                programs << (name.isEmpty() ? AppInfo::find(u"org.kde."_s + command).value(u"name"_s, command).toString() : name);
            }
            if (!programs.isEmpty())
                body += u'\n' + words("@info notification: the apps keeping a device busy", "In use by: %1", programs.join(", "_L1));
            notify(busyTitle(device["kind"_L1].toString()), body);
        }
    }
}

void Devices::plugged(const QJsonObject &device)
{
    // Settings' AutoPlay page: "open", "nothing", else ask
    const KSharedConfigPtr file = KSharedConfig::openConfig(u"rayeshellrc"_s);
    file->reparseConfiguration();
    const KConfigGroup group = file->group(u"AutoPlay"_s);
    const QString kind = device["kind"_L1].toString();
    const QString drive = group.readEntry("RemovableDrive", QString());
    QString choice = kind == "memoryCard"_L1 ? group.readEntry("MemoryCard", drive) : drive;
    if (!group.readEntry("Enabled", true))
        choice = u"nothing"_s;

    const QJsonArray volumes = device["volumes"_L1].toArray();
    const QString first = volumes.first()["id"_L1].toString();
    for (const QJsonValue &volume : volumes) {
        const QString id = volume["id"_L1].toString();
        raye_drives_ask(m_drives, choice == "open"_L1 && id == first ? 1 : 0, id.toUtf8().constData());
    }
    if (choice == "open"_L1 || choice == "nothing"_L1)
        return;
    notify(ki18ndc("raye_shell_devices", "@title notification: a USB drive was plugged in", "%1 (%2)").subs(kindName(kind)).subs(deviceName(device)).toString(),
           words("@info notification", "Select to choose what happens with removable drives."),
           {u"default"_s, QString(), u"open"_s, words("@action:button notification", "Open folder to view files"), u"nothing"_s,
            words("@action:button notification", "Take no action")},
           first);
}

void Devices::eject(const QString &drive) { raye_drives_ask(m_drives, 2, drive.toUtf8().constData()); }
void Devices::open(const QString &volume) { raye_drives_ask(m_drives, 1, volume.toUtf8().constData()); }

void Devices::answered(uint id, const QString &action)
{
    const QString volume = m_toasts.take(id);
    if (!volume.isEmpty() && (action == "open"_L1 || action == "default"_L1))
        open(volume);
}

void Devices::closed(uint id)
{
    m_toasts.remove(id);
}

QVariantList Devices::menuRows(const QJsonArray &devices)
{
    QVariantList rows;
    const auto add = [&rows](const char *kind, const QJsonValue &id, const QString &text, const QString &detail = {}) {
        rows << QVariantMap{{u"kind"_s, QString::fromLatin1(kind)}, {u"udi"_s, id.toString()}, {u"text"_s, text}, {u"detail"_s, detail}};
    };
    for (const QJsonValue &value : devices) {
        const QJsonObject device = value.toObject();
        if (!rows.isEmpty())
            add("separator", {}, {});
        const QString kind = kindName(device["kind"_L1].toString());
        add("eject", device["id"_L1], words("@action:inmenu", "Eject %1", deviceName(device)),
            device["size"_L1].toDouble() > 0 ? ki18ndc("raye_shell_devices", "@info size and kind of a device: 7.5 GB USB drive", "%1 %2")
                                                   .subs(sizeText(device["size"_L1])).subs(kind).toString()
                                             : kind);
        const QJsonArray volumes = device["volumes"_L1].toArray();
        const auto mounted = [](const QJsonValue &v) { return !v["path"_L1].toString().isEmpty(); };
        const bool several = std::count_if(volumes.begin(), volumes.end(), mounted) > 1;
        for (const QJsonValue &volume : volumes) {
            if (mounted(volume))
                add("open", volume["id"_L1],
                    several ? words("@action:inmenu", "Open %1 in Files", nameOf(volume.toObject())) : words("@action:inmenu", "Open in Files"));
        }
    }
    return rows;
}

void Devices::notify(const QString &title, const QString &body, const QStringList &actions, const QString &volume)
{
    QDBusMessage message = QDBusMessage::createMethodCall(s_service, s_path, s_service, u"Notify"_s);
    message << words("@title notification source", "Devices") << uint(0) << u"drive-removable-media"_s << title << body << actions
            << QVariantMap{{u"desktop-entry"_s, u"org.raye.files"_s}} << int(-1);
    auto *watch = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(message), this);
    connect(watch, &QDBusPendingCallWatcher::finished, this, [this, volume](QDBusPendingCallWatcher *done) {
        done->deleteLater();
        const QDBusPendingReply<uint> reply = *done;
        if (!reply.isError() && !volume.isEmpty())
            m_toasts.insert(reply.value(), volume);
    });
}
