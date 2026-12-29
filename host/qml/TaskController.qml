// The taskbar's tasks: the Rust core's rows (Tasks) with what needs the
// settings, the app launcher or the sound server. One per taskbar.
import QtQuick
import org.raye.desktop
import org.raye.shell

QtObject {
    id: controller

    property bool grouped: true
    property bool showPins: true
    property rect onlyScreen
    // TaskExtras, one for every taskbar
    property var extras: null
    readonly property int revision: rows.revision

    // The buttons by place. A window can come to a button that does not move,
    // so refresh its geometry after every change, once it has settled.
    property var places: ({})
    function publishGeometry(i, item) { places[i] = item; settle.restart() }
    onRevisionChanged: settle.restart()
    readonly property Timer settle: Timer {
        interval: 100
        onTriggered: {
            for (const i in controller.places) {
                const item = controller.places[i]
                if (!item)
                    delete controller.places[i]
                else if (item.visible)
                    TaskPlaces.tell(controller.rows.windowsOf(Number(i)).map(w => w.winId), item)
            }
        }
    }

    readonly property Tasks rows: Tasks {
        pinned: ShellSettings.taskbarPinned
        grouped: controller.grouped
        showPins: controller.showPins
        onlyScreen: controller.onlyScreen
        onPinsWanted: pins => ShellSettings.taskbarPinned = pins
    }

    function counts() { return rows.counts() }
    function launch(i) {
        const id = rows.desktopId(i)
        if (id)
            Launcher.launch(id)
    }
    function newInstance(i) { launch(i) }
    function activate(i) { rows.activate(i) }
    function minimize(i) { rows.minimize(i) }
    function cycle(i) { rows.cycle(i) }
    function close(i) { rows.close(i) }
    function desktopId(i) { return rows.desktopId(i) }
    function taskAt(i) { return rows.taskAt(i) }
    function windowsOf(i) { return rows.windowsOf(i) }
    function activateWindow(i, child) { rows.activateWindow(i, child) }
    function closeWindow(i, child) { rows.closeWindow(i, child) }
    function isPinned(i) { return rows.isPinned(i) }
    function togglePin(i) { rows.togglePin(i) }
    function move(from, to) { rows.move(from, to) }
    function endTask(i, pid) {
        if (pid > 1 && ShellSettings.endTask)
            Launcher.endProcess(pid)
    }
    // files dropped on a button
    function openUrls(i, urls) { rows.openUrls(i, urls) }

    readonly property int audioRevision: extras ? extras.audioRevision : 0
    function audioOf(i) { return extras ? extras.audioOf(rows.task(i)) : null }
    function setVolume(i, percent) { if (extras) extras.setVolume(rows.task(i), percent) }
    function toggleMute(i) { if (extras) extras.toggleMute(rows.task(i)) }
}
