// One icon of the desktop: the picture, two lines of name, and what shows
// that it is pointed at or selected. The clicks are DesktopIcons' own.
import QtQuick
import org.kde.kirigami as Kirigami
import org.raye.shell

Item {
    id: icon

    // the roles of the files' model
    required property int index
    required property var decoration
    required property string displayWrapped
    required property string display
    required property bool selected
    required property bool blank
    required property bool isLink

    property int iconSize: 64
    property bool hovered: false
    property bool current: false
    property bool renaming: false
    property bool full: false // the whole name, not two lines
    property bool target: false // something is dragged over it

    // being dragged: its picture follows the pointer
    opacity: blank ? 0.35 : 1

    Accessible.role: Accessible.ListItem
    Accessible.name: display
    Accessible.selected: selected
    Accessible.focusable: true

    Rectangle {
        width: parent.width
        // the only selected icon shows its name in full
        height: Math.max(parent.height, label.y + label.height + 4)
        radius: ShellTokens.radiusButton
        color: icon.selected || icon.target ? Qt.alpha(ShellTokens.accent, icon.hovered ? 0.45 : 0.35)
             : icon.hovered ? Qt.rgba(1, 1, 1, 0.12) : "transparent"
        border.width: icon.current || icon.selected || icon.target ? 1 : 0
        border.color: Qt.alpha(ShellTokens.accent, 0.8)
    }

    Kirigami.Icon {
        id: picture
        anchors.horizontalCenter: parent.horizontalCenter
        y: 6
        width: icon.iconSize
        height: icon.iconSize
        source: icon.decoration
        animated: false

        Kirigami.Icon {
            visible: icon.isLink
            width: Math.max(16, icon.iconSize / 4)
            height: width
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            source: "emblem-symbolic-link"
        }
    }

    Text {
        id: label
        anchors.top: picture.bottom
        anchors.topMargin: 4
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 4
        visible: !icon.renaming
        text: icon.displayWrapped
        font: ShellTokens.caption
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        elide: Text.ElideRight
        maximumLineCount: icon.full ? 6 : 2
        textFormat: Text.PlainText
        color: "#ffffff"
        style: Text.Outline
        styleColor: Qt.rgba(0, 0, 0, 0.7)
    }
}
