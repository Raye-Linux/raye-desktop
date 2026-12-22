// What the buttons of every taskbar share: the apps' unread counts, their
// sound, and the rules for both, which are the installed Raye taskbar's own.
import QtQuick
import org.raye.desktop
import org.raye.shell

Item {
    id: extras

    property var badges: ({})
    readonly property int audioRevision: audio.item ? audio.item.revision : 0
    property var pidMatched: ({})

    readonly property var rules: {
        const file = Views.url("org.raye.taskbar", "taskbarlogic.js")
        if (file.toString() === "")
            return null
        return Qt.createQmlObject(`import QtQuick
import "${file}" as Logic
QtObject {
    function entry(counts, app, said) { return Logic.applyLauncherEntry(counts, app, said) }
    function gone(counts, app) { return Logic.dropLauncherEntry(counts, app) }
    function streams(all, task, parent, matched) { return Logic.streamsOf(all, task, parent, matched) }
    function state(streams, normal) { return Logic.audioState(streams, normal) }
    function volume(percent, normal) { return Logic.streamVolume(percent, normal) }
}`, extras, "taskbarrules")
    }

    // --- unread counts: only what an app says of itself ----------------------

    LauncherEntryWatcher {
        active: ShellSettings.badges && extras.rules !== null
        onActiveChanged: if (!active) extras.badges = ({})
        onEntryUpdate: (app, said) => extras.badges = extras.rules.entry(extras.badges, app, said)
        onEntryGone: app => extras.badges = extras.rules.gone(extras.badges, app)
    }

    // --- sound ---------------------------------------------------------------

    Loader {
        id: audio
        asynchronous: true
        source: Views.url("org.raye.taskbar", "AppAudio.qml")
    }

    // task: { appId, appName, pids }
    function streams(task) {
        return audio.item && rules ? rules.streams(audio.item.streams(), task, pid => Launcher.parentPid(pid), pidMatched) : []
    }
    function audioOf(task) { return audio.item && rules ? rules.state(streams(task), audio.item.normalVolume) : null }
    function setVolume(task, percent) {
        for (const stream of streams(task)) {
            stream.setVolume(rules.volume(percent, audio.item.normalVolume))
            if (percent > 0 && stream.muted)
                stream.setMuted(false)
        }
    }
    function toggleMute(task) {
        const all = streams(task)
        const muted = all.every(s => s.muted)
        for (const stream of all)
            stream.setMuted(!muted)
    }
}
