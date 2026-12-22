// What the shell's windows decide (host/qml/shelllogic.js).
import QtQuick
import QtTest
import "../host/qml/shelllogic.js" as Logic

TestCase {
    name: "ShellLogic"

    function test_oneBarPerScreen() {
        const s = Logic.uniqueScreens([{ name: "A" }, { name: "A" }, { name: "B" }])
        compare(s.length, 2)
        compare(s[1].name, "B")
        compare(Logic.uniqueScreens(undefined).length, 0)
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
}
