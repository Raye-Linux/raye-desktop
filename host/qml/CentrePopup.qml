// The notification centre (Win+N, or a click on the clock): the clock
// applet's own Centre (notifications over the calendar), bottom right
// above the clock, fed from the shell's notification history.
import QtQuick
import org.raye.desktop
import org.raye.shell

import "shelllogic.js" as Logic

Flyout {
    id: popup

    property date now: new Date()
    property int focusMinutes: 30
    layerName: "raye-centre"
    title: i18nd("raye_shell_clock", "Notifications")
    content: loader.item
    // its cards change their height while it is open: the window does not
    box: Qt.rect(loader.x, 0, loader.width, spaceHeight)
    readonly property bool open: visible
    // the calendar alone: the notifications are with the quick settings
    property bool calendarOnly: false
    readonly property int focusRemaining: Logic.focusRemaining(ShellSettings.focusUntil, now)
    readonly property bool doNotDisturb: Logic.dndActive(Notifications.until, now, false)

    onOutsideClicked: close()

    property var events: []
    Connections {
        target: Agenda
        function onReady(json) { popup.events = Logic.parseAgenda(json) }
    }

    QtObject {
        id: controller

        function close(row) { Notifications.dismiss(Notifications.idAt(row)) }
        function clearAll() { Notifications.clearAll() }
        function invokeDefault(row) {
            Notifications.invoke(Notifications.idAt(row), "default")
            popup.close()
        }
        function invokeAction(row, actionId) {
            Notifications.invoke(Notifications.idAt(row), actionId)
        }
        // The native model has no job rows. Retain the clock API 2 method.
        function killJob(row) {}
        function toggleDnd() {
            if (popup.doNotDisturb) {
                stopFocus()
            } else {
                const until = new Date()
                until.setFullYear(until.getFullYear() + 100)
                Notifications.until = until
            }
        }
        function startFocus(minutes) {
            const until = new Date(Date.now() + minutes * 60000)
            popup.focusMinutes = minutes
            ShellSettings.focusUntil = until
            Notifications.until = until
        }
        function stopFocus() {
            ShellSettings.focusUntil = new Date(NaN)
            Notifications.until = new Date(NaN)
        }
        function openClock() {
            popup.close()
            Launcher.launch("org.raye.clock.desktop")
        }
        function requestAgenda(from, to) { Agenda.ask(from, to) }
        function openCalendar(day, isNew) {
            popup.close()
            Launcher.openUrl("raye-calendar:?" + (isNew ? "new=" : "day=") + day)
        }
    }

    Loader {
        id: loader
        focus: true
        active: false
        source: Views.url("org.raye.clock", "Centre.qml")
        // the cards' shadow margin sits outside the 12 px from the edges
        // the far corner of the free screen; under a bar at the top
        anchors.right: parent.right
        anchors.bottom: ShellTokens.barEdge === "top" ? undefined : parent.bottom
        anchors.top: ShellTokens.barEdge === "top" ? parent.top : undefined
        anchors.rightMargin: ShellTokens.flyoutGap - (item ? item.margin : 0)
        anchors.bottomMargin: ShellTokens.flyoutGap - (item ? item.margin : 0)
        anchors.topMargin: ShellTokens.flyoutGap - (item ? item.margin : 0)
        onLoaded: {
            item.model = Notifications
            item.controller = controller
            item.now = Qt.binding(() => popup.now)
            item.calendarAvailable = Agenda.available
            item.calendarEvents = Qt.binding(() => popup.events)
            item.doNotDisturb = Qt.binding(() => popup.doNotDisturb)
            item.focusRemaining = Qt.binding(() => popup.focusRemaining)
            item.calendarOnly = Qt.binding(() => popup.calendarOnly)
            item.focusMinutes = Qt.binding(() => popup.focusMinutes)
            item.requestClose.connect(popup.close)
            item.closed.connect(() => popup.visible = false)
        }
    }

    function show() {
        loader.active = true
        const c = loader.item
        if (!c)
            return
        c.calendarCard.selected = new Date()
        c.calendarCard.showToday()
        c.prepare(Math.max(300, popup.spaceHeight - ShellTokens.flyoutGap - 2 * 12 - 2 * c.margin))
        c.shown = true
        visible = true
        c.animated = true
        requestActivate()
        if (!calendarOnly)
            markRead()
    }
    function markRead() {
        Notifications.markRead()
    }
    function close() {
        if (visible && loader.item)
            loader.item.shown = false
    }
    function toggle() {
        if (visible)
            close()
        else
            show()
    }
}
