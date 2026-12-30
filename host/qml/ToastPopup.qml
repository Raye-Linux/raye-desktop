// A passive layer-shell surface. Actions and expiry belong to the server.
import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell
import org.raye.desktop
import org.raye.shell

import "shelllogic.js" as Logic

Window {
    id: popup
    property bool suppressed: false
    // what an open panel has of this corner, and the height there is
    property int taken: 0
    property int space: 0
    readonly property int lift: Logic.toastLift(taken, height, space)
    onLiftChanged: Views.setLayerMargins(popup.LayerShell.Window, top ? lift : 0, top ? 0 : lift)
    onTopChanged: liftChanged()
    readonly property var note: Notifications.toast
    readonly property bool top: ShellTokens.barEdge === "top"
    width: 368
    height: card.height + 24
    color: "transparent"
    transientParent: null
    flags: Qt.FramelessWindowHint | Qt.WindowDoesNotAcceptFocus
    visible: !!note.id && !suppressed
    LayerShell.Window.scope: "raye-notification"
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: LayerShell.Window.AnchorRight
                               | (top ? LayerShell.Window.AnchorTop : LayerShell.Window.AnchorBottom)
    LayerShell.Window.exclusionZone: 0
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone

    Rectangle {
        id: card
        x: 12
        y: 12
        width: parent.width - 24
        height: content.height + 28
        radius: ShellTokens.radiusButton
        color: ShellTokens.taskbar
        border.color: popup.note.urgency === 2 ? ShellTokens.accent : Qt.rgba(0.5, 0.5, 0.5, 0.4)
        MouseArea {
            anchors.fill: parent
            enabled: !!popup.note.hasDefaultAction
            onClicked: Notifications.invoke(popup.note.id, "default")
        }
        Column {
            id: content
            x: 16
            y: 14
            spacing: 6
            width: parent.width - 32
            Text {
                width: parent.width - 24
                text: popup.note.applicationName || ""
                textFormat: Text.PlainText
                color: ShellTokens.taskbarText
                opacity: 0.8
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                text: popup.note.summary || ""
                textFormat: Text.PlainText
                font.bold: true
                color: ShellTokens.taskbarText
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                visible: text.length > 0
                text: popup.note.body || ""
                textFormat: Text.PlainText
                color: ShellTokens.taskbarText
                wrapMode: Text.Wrap
                maximumLineCount: 5
                elide: Text.ElideRight
            }
            Flow {
                width: parent.width
                spacing: 6
                Repeater {
                    model: popup.note.actionLabels || []
                    delegate: Rectangle {
                        required property string modelData
                        required property int index
                        width: Math.min(300, label.implicitWidth + 24)
                        height: 30
                        radius: ShellTokens.radiusButton
                        color: ShellTokens.accent
                        Text {
                            id: label
                            anchors.centerIn: parent
                            width: parent.width - 24
                            text: modelData
                            textFormat: Text.PlainText
                            color: ShellTokens.textOnAccent
                            elide: Text.ElideRight
                        }
                        TapHandler { onTapped: Notifications.invoke(popup.note.id, popup.note.actionNames[index]) }
                    }
                }
            }
        }
        Text {
            anchors.right: parent.right
            anchors.top: parent.top
            width: 42
            height: 42
            text: "×"
            font.pixelSize: 20
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            color: ShellTokens.taskbarText
            TapHandler { onTapped: Notifications.dismiss(popup.note.id) }
        }
    }
}
