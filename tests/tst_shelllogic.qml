// What the shell's windows decide (host/qml/shelllogic.js).
import QtQuick
import QtTest
import "../host/qml/shelllogic.js" as Logic

TestCase {
    name: "ShellLogic"

    function test_iconSizeName() {
        compare([22, 32, 48, 64, 96, 256].map(Logic.iconSizeName), ["small", "small", "medium", "medium", "large", "large"])
    }
    function test_oneBarPerScreen() {
        const s = Logic.uniqueScreens([{ name: "A" }, { name: "A" }, { name: "B" }])
        compare(s.length, 2)
        compare(s[1].name, "B")
        compare(Logic.uniqueScreens(undefined).length, 0)
    }

    function test_popupWindowIsAsLargeAsWhatItShows() {
        compare(Logic.flyoutCrop(Qt.rect(300, 40, 640, 700), 1280, 752, "bottom"), Qt.rect(276, 16, 688, 736))
        compare(Logic.flyoutCrop(Qt.rect(900, 400, 380, 340), 1280, 752, "bottom"), Qt.rect(876, 376, 404, 376))
        compare(Logic.flyoutCrop(Qt.rect(12, 12, 640, 700), 1232, 800, "left"), Qt.rect(0, 0, 676, 736))
    }

    function test_whatIsLeftOfAFocusSession() {
        compare(Logic.focusFraction(900, 30), 0.5)
        compare(Logic.focusFraction(3600, 30), 1)
        compare(Logic.focusFraction(0, 30), -1)
    }

    function test_clockFollowsTheRegionUnlessChosen() {
        verify(!Logic.use24h("auto", "h:mm AP"))
        verify(Logic.use24h("auto", "HH:mm"))
        verify(Logic.use24h("true", "h:mm AP"))
        verify(!Logic.use24h(false, "HH:mm"))
    }

    function test_hiddenBar() {
        verify(Logic.barHidden(true, false, false))
        verify(!Logic.barHidden(true, true, false))
        verify(!Logic.barHidden(true, false, true))
        verify(!Logic.barHidden(false, false, false))
        compare(Logic.surfaceHeight(48, true), Logic.HIDDEN_STRIP)
        compare(Logic.exclusiveZone(48, true), 0)
        compare(Logic.exclusiveZone(48, false), 48)
    }

    function test_levels() {
        compare(Logic.osdFor("volume", { volume: 40, muted: false }).value, 40)
        compare(Logic.osdFor("volume", { volume: 40, muted: true }).text, "muted")
        compare(Logic.osdFor("microphone", {}).text, "micMuted")
        compare(Logic.osdFor("something", {}), null)
    }

    function test_doNotDisturb() {
        const now = new Date(2026, 11, 22, 12, 0, 0)
        verify(Logic.dndActive(new Date(2026, 11, 22, 13, 0, 0), now, false))
        verify(!Logic.dndActive(new Date(2026, 11, 22, 11, 0, 0), now, false))
        verify(Logic.dndActive(undefined, now, true))
        compare(Logic.focusRemaining(new Date(now.getTime() + 1500), now), 2)
        compare(Logic.focusRemaining(new Date(NaN), now), 0)
    }

    function test_trayIconsAskingForAttentionAreOnTheBar() {
        const items = [{ key: "a", attention: false }, { key: "b", attention: true }]
        compare(Logic.trayOnBar(items).map(i => i.key), ["b"])
        compare(Logic.trayInFlyout(items).map(i => i.key), ["a"])
        compare(Logic.trayOnBar([]).length, 0)
    }

    function test_iconsUnderThePointerAndInARectangle() {
        const cell = Logic.iconCell(64)
        const cells = [Qt.point(0, 0), Qt.point(0, 1), Qt.point(2, 1)]
        compare(Logic.iconAt(cells, 5, 5, cell), 0)
        compare(Logic.iconAt(cells, 2 * cell.width + 5, cell.height + 5, cell), 2)
        compare(Logic.iconAt(cells, cell.width + 5, 5, cell), -1)
        compare(Logic.iconsIn(cells, Qt.rect(0, 0, 20, 2 * cell.height), cell), [0, 1])
        // only the margin between two icons
        compare(Logic.iconsIn(cells, Qt.rect(20, cell.height - 4, 10, 8), cell), [])
        // the icons of another screen have no place here
        compare(Logic.iconAt([undefined, Qt.point(0, 0)], 5, 5, cell), 1)
        compare(Logic.iconsIn([undefined, Qt.point(0, 0)], Qt.rect(0, 0, 20, 20), cell), [1])
        const at = Logic.cellAt(-5, 9999, cell, 10, 6)
        compare(at.x, 0)
        compare(at.y, 5)
    }

    function test_iconSizes() {
        compare(Logic.nextIconSize(64, 120), 96)
        compare(Logic.nextIconSize(64, -120), 48)
        compare(Logic.nextIconSize(256, 120), 256)
        compare(Logic.nextIconSize(22, -120), 22)
    }

    function test_renameSelectsTheNameWithoutItsExtension() {
        compare(Logic.stemLength("note.txt"), 4)
        compare(Logic.stemLength(".hidden"), 7)
        compare(Logic.stemLength("Folder"), 6)
    }

    function test_iconsStayClearOfTheTaskbar() {
        const bottom = Logic.freeArea(1280, 800, "bottom", 48)
        compare(bottom.height, 752)
        compare(bottom.y, 0)
        const left = Logic.freeArea(1280, 800, "left", 48)
        compare(left.x, 48)
        compare(left.width, 1232)
    }

    function test_centredStart() {
        compare(Logic.centredStart(1280, 560, 190, 8), 360) // in the middle
        compare(Logic.centredStart(1024, 700, 190, 8), 126) // 162 would run into the clock
        compare(Logic.centredStart(1024, 900, 190, 8), 8)
    }

    function test_agenda() {
        const events = Logic.parseAgenda('[{"title":"Dentist","start":"2026-11-01T09:30:00","end":"2026-11-01T10:30:00","allDay":false},'
                                         + '{"title":"broken","start":"never"}]')
        compare(events.length, 1)
        compare(events[0].start.getHours(), 9)
        compare(Logic.parseAgenda("no answer").length, 0)
    }

    function test_aNotificationLeavesTheQuickSettingsFree() {
        compare(Logic.toastLift(0, 100, 1000), 0)
        compare(Logic.toastLift(282, 100, 1032), 282)
        compare(Logic.toastLift(950, 100, 1000), 0)
    }
}
