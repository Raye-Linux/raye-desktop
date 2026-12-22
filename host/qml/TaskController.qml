// The taskbar's tasks: the Rust core's rows (Tasks) with what needs the
// settings, the app launcher or the sound server. One per taskbar.
import QtQuick
import org.raye.desktop
import org.raye.shell

QtObject {
    id: controller

    property bool grouped: true
    property bool showPins: true
    readonly property int revision: rows.revision

    readonly property Tasks rows: Tasks {
        pinned: ShellSettings.taskbarPinned
        grouped: controller.grouped
        showPins: controller.showPins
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
    function windowsOf(i) { return rows.windowsOf(i) }
    function activateWindow(i, child) { rows.activateWindow(i, child) }
    function closeWindow(i, child) { rows.closeWindow(i, child) }
    function isPinned(i) { return rows.isPinned(i) }
    function togglePin(i) { rows.togglePin(i) }
    function move(from, to) { rows.move(from, to) }
    function endTask(i) {
        const pid = rows.pidOf(i)
        if (pid > 1 && ShellSettings.endTask)
            Launcher.endProcess(pid)
    }
    // dropping files on a button: not in the preview yet
    function openUrls(i, urls) {}
}
