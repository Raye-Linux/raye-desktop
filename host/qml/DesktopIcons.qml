// The icons of the desktop: the files of the user's Desktop folder, where
// the user puts them. KIO does everything to the files (open, rename, copy,
// trash, undo), as in Files; here are only the places, the selection and keys.
import QtQuick
import QtQuick.Window
import org.kde.draganddrop as DragDrop
import org.kde.private.desktopcontainment.folder as Folder
import org.raye.desktop
import org.raye.shell
import "shelllogic.js" as Logic

FocusScope {
    id: view

    // the name of its screen: an icon belongs to one
    property string screenName: ""
    readonly property int iconSize: Desktop.options.iconSize
    readonly property bool showIcons: Desktop.options.showIcons
    readonly property size cell: Logic.iconCell(iconSize)
    readonly property int columns: Math.floor(width / cell.width)
    readonly property int rows: Math.floor(height / cell.height)
    // Qt.point(column, row) of each row of the model, undefined for an icon
    // of another screen: the keys and the selection never reach it
    property var cells: []
    property int current: -1
    property int anchor: -1
    // the same two by name: rows move when files come and go
    property string currentName: ""
    property string anchorName: ""
    property int hoverRow: -1
    property int dropRow: -1
    property int renaming: -1
    property int selectedCount: 0

    Accessible.role: Accessible.List
    Accessible.name: i18nd("raye_desktop", "Desktop")
    // a screen reader reads the icon that has the keys; what the icon does
    // not use comes back to the keys below
    onCurrentChanged: focusCurrent()
    function focusCurrent() {
        const item = icons.itemAt(current)
        if (item && renaming < 0)
            item.focus = true
    }

    // --- the files -----------------------------------------------------------

    Folder.FolderModel {
        id: files
        url: "desktop:/"
        parseDesktopFiles: true
        previews: true
        previewPlugins: [] // read as the usual ones
        sortDirsFirst: true
        sortMode: ({ name: 0, size: 1, date: 2, type: 6 })[Desktop.options.sortBy] || 0
        sortDesc: Desktop.options.sortDescending
        onListingCompleted: arrange.restart()
        onSelectionChanged: view.selectedCount = view.selectedRows().length
        onRequestRename: view.rename(view.current)
        onPopupMenuAboutToShow: Desktop.menuFrom(view)
    }
    Folder.ItemViewAdapter {
        id: adapter
        adapterView: view
        adapterModel: files
        adapterIconSize: view.iconSize
        adapterVisibleArea: Qt.rect(0, 0, view.width, view.height)
        // once it knows its model: the previews ask for it at once
        Component.onCompleted: files.viewAdapter = adapter
    }
    Connections {
        target: files
        function onRowsInserted() { arrange.restart() }
        function onRowsRemoved() { arrange.restart() }
        function onModelReset() { arrange.restart() }
        function onLayoutChanged() { arrange.restart() }
        // one role is a selection or a preview; a file that changed is all of them
        function onDataChanged(first, last, roles) { if (roles.length !== 1) arrange.restart() }
    }
    Connections {
        target: Desktop
        function onChanged() { arrange.restart() }
        function onUsed(screen) {
            if (screen !== view.screenName)
                files.clearSelection()
        }
    }
    onColumnsChanged: arrange.restart()
    onRowsChanged: arrange.restart()
    onScreenNameChanged: arrange.restart()

    // Once for everything that changes together. Never while the folder is
    // still being read: its files come in no order, and would keep it.
    Timer {
        id: arrange
        interval: 0
        onTriggered: {
            if (!view.showIcons) {
                // what is not seen must not be trashed by a key
                view.cells = []
                files.clearSelection()
            } else if (files.status === Folder.FolderModel.Ready && view.screenName !== "" && view.columns > 0 && view.rows > 0) {
                view.cells = Desktop.layout(files, view.columns, view.rows, view.screenName)
                view.dropHidden()
            }
            // a new or renamed file moves the others to other rows
            view.hoverRow = mouse.containsMouse ? view.rowAt(mouse.mouseX, mouse.mouseY) : -1
            view.current = Desktop.rowOf(files, view.currentName)
            view.anchor = Desktop.rowOf(files, view.anchorName)
            if (view.renaming >= 0) {
                view.renaming = Desktop.rowOf(files, editor.was)
                if (view.renaming < 0)
                    view.endRename()
            }
        }
    }

    // --- the selection ---------------------------------------------------------

    function cellAt(x, y) { return Logic.cellAt(x, y, cell, columns, rows) }
    function rowAt(x, y) { return Logic.iconAt(cells, x, y, cell) }

    function selectedRows() {
        const out = []
        for (let i = 0; i < cells.length; ++i) {
            if (cells[i] && files.isSelected(i))
                out.push(i)
        }
        return out
    }
    function select(row) {
        files.clearSelection()
        files.setSelected(row)
        setCurrent(row, true)
    }
    // an icon that went to another screen must not be trashed from here
    function dropHidden() {
        const seen = selectedRows()
        if (cells.some((c, i) => !c && files.isSelected(i)))
            files.updateSelection(seen, false)
    }
    function selectRange(from, to) {
        const rows = []
        for (let i = Math.min(from, to); i <= Math.max(from, to); ++i) {
            if (cells[i])
                rows.push(i)
        }
        files.updateSelection(rows, false)
    }
    function setCurrent(row, asAnchor) {
        current = row
        currentName = Desktop.fileName(files, row)
        if (asAnchor) {
            anchor = row
            anchorName = currentName
        }
    }
    function openSelected() {
        const selected = selectedRows()
        if (selected.length > 1)
            files.runSelected()
        else if (selected.length === 1)
            files.run(selected[0])
    }

    // the pictures that follow the pointer, ready before the drag starts
    property var grabs: []
    function grabSelected() {
        grabs = []
        for (const row of selectedRows()) {
            const item = icons.itemAt(row)
            if (item)
                item.grabToImage(result => {
                    grabs.push(result)
                    files.addItemDragImage(row, item.x, item.y, item.width, item.height, result.image)
                })
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton

        property int pressRow: -1
        property string pressName: ""
        property point pressAt
        property bool wasSelected: false
        property bool dragged: false

        onPressed: event => {
            view.commitRename()
            view.forceActiveFocus()
            Desktop.used(view.screenName)
            dragged = false
            pressAt = Qt.point(event.x, event.y)
            pressRow = view.rowAt(event.x, event.y)
            pressName = pressRow >= 0 ? Desktop.fileName(files, pressRow) : ""
            const many = event.modifiers & (Qt.ControlModifier | Qt.ShiftModifier)
            if (pressRow < 0) {
                if (!many)
                    files.clearSelection()
                files.pinSelection()
                if (event.button === Qt.RightButton)
                    view.openMenu(event.x, event.y)
                return
            }
            wasSelected = files.isSelected(pressRow)
            if (event.button === Qt.LeftButton && (event.modifiers & Qt.ShiftModifier) && view.anchor >= 0) {
                view.selectRange(view.anchor, pressRow)
                view.setCurrent(pressRow, false)
            } else if (event.button === Qt.LeftButton && (event.modifiers & Qt.ControlModifier)) {
                files.toggleSelected(pressRow)
                view.setCurrent(pressRow, true)
            } else if (!wasSelected) {
                view.select(pressRow)
            } else {
                view.setCurrent(pressRow, false)
            }
            if (event.button === Qt.RightButton)
                files.openContextMenu(view, event.modifiers)
            else
                view.grabSelected()
        }
        onPositionChanged: event => {
            view.hoverRow = view.rowAt(event.x, event.y)
            if (!(pressedButtons & Qt.LeftButton))
                return
            if (!dragged && Math.abs(event.x - pressAt.x) + Math.abs(event.y - pressAt.y) < Application.styleHints.startDragDistance)
                return
            const first = !dragged
            dragged = true
            if (pressRow < 0) {
                band.to(pressAt, event)
                files.updateSelection(Logic.iconsIn(view.cells, band, view.cell), !!(event.modifiers & Qt.ControlModifier))
            } else if (first && files.isSelected(pressRow)) {
                Desktop.grabbed = view.cellAt(pressAt.x, pressAt.y)
                files.dragSelected(event.x, event.y)
            }
        }
        onReleased: event => {
            const click = !dragged && event.button === Qt.LeftButton && pressRow >= 0
                          && !(event.modifiers & (Qt.ControlModifier | Qt.ShiftModifier))
            if (band.visible) {
                band.visible = false
                files.unpinSelection()
            }
            // files that came or went since the press moved the rows
            if (!click || Desktop.fileName(files, pressRow) !== pressName)
                return
            if (wasSelected)
                view.select(pressRow)
            if (Application.styleHints.singleClickActivation)
                view.openSelected()
        }
        onDoubleClicked: event => {
            const row = view.rowAt(event.x, event.y)
            const plain = !(event.modifiers & (Qt.ControlModifier | Qt.ShiftModifier))
            if (plain && files.isSelected(row) && event.button === Qt.LeftButton && !Application.styleHints.singleClickActivation)
                view.openSelected()
        }
        onCanceled: { band.visible = false; files.unpinSelection() }
        onExited: view.hoverRow = -1
        // Ctrl and the wheel: larger or smaller icons
        onWheel: wheel => {
            if (wheel.modifiers & Qt.ControlModifier)
                Desktop.setOption("iconSize", Logic.nextIconSize(view.iconSize, wheel.angleDelta.y))
        }
    }

    // --- what is dropped here --------------------------------------------------

    DragDrop.DropArea {
        anchors.fill: parent
        preventStealing: true

        // on a folder or a program, else -1; an icon is no target for itself
        function targetRow(event) {
            const row = view.rowAt(event.x, event.y)
            return row >= 0 && !(files.dragging && files.isSelected(row)) && Desktop.takesDrops(files, row) ? row : -1
        }
        onDragMove: event => view.dropRow = targetRow(event)
        onDragLeave: view.dropRow = -1
        onDrop: event => {
            view.dropRow = -1
            const row = targetRow(event)
            const at = view.cellAt(event.x, event.y)
            if (row < 0 && files.dragInProgressAnywhere) {
                // our own icons, put elsewhere or on another screen: no file moves
                const from = Desktop.grabbed, urls = event.mimeData.urls
                Desktop.move(files, urls, Qt.point(at.x - from.x, at.y - from.y), view.columns, view.rows, view.screenName)
                if (!files.dragging) {
                    Desktop.used(view.screenName)
                    files.updateSelection(urls.map(url => Desktop.rowOfFile(files, url)).filter(r => r >= 0), false)
                    view.forceActiveFocus()
                }
                return
            }
            if (row < 0)
                Desktop.expect(files, event.mimeData.urls, at, view.screenName)
            files.drop(view, event, row)
        }
    }

    // --- the icons -------------------------------------------------------------

    Repeater {
        id: icons
        model: view.showIcons ? files : null
        delegate: DesktopIcon {
            readonly property var place: view.cells[index]
            visible: place !== undefined
            x: place ? place.x * view.cell.width + 2 : 0
            y: place ? place.y * view.cell.height + 2 : 0
            z: selected ? 1 : 0
            width: view.cell.width - 4
            height: view.cell.height - 4
            iconSize: view.iconSize
            full: selected && view.selectedCount === 1
            hovered: view.hoverRow === index
            current: view.current === index && view.activeFocus
            renaming: view.renaming === index
            target: view.dropRow === index
        }
    }

    // the rectangle drawn to select
    Rectangle {
        id: band
        visible: false
        z: 2
        color: Qt.alpha(ShellTokens.accent, 0.2)
        border.width: 1
        border.color: ShellTokens.accent
        function to(a, b) {
            x = Math.min(a.x, b.x)
            y = Math.min(a.y, b.y)
            width = Math.abs(a.x - b.x)
            height = Math.abs(a.y - b.y)
            visible = true
        }
    }

    // --- rename ----------------------------------------------------------------

    function rename(row) {
        const item = icons.itemAt(row)
        if (!item || !item.visible)
            return
        renaming = row
        editor.was = Desktop.fileName(files, row)
        editor.text = editor.was
        editor.forceActiveFocus()
        editor.select(0, editor.was === item.display ? files.fileExtensionBoundary(row) : Logic.stemLength(editor.was))
    }
    function commitRename() {
        if (renaming < 0)
            return
        const row = renaming
        // the folder may have changed while typing: only ever the same file
        const same = Desktop.fileName(files, row) === editor.was
        const changed = editor.text !== editor.was
        const name = editor.text.trim().replace(/\//g, "\u2044")
        endRename()
        if (!same || !changed || name === "" || name === "." || name === ".." || name === editor.was)
            return
        Desktop.renaming(files, editor.was, name)
        files.rename(row, name)
    }
    function endRename() {
        renaming = -1
        // the scope would hand the keys back to the hidden field
        editor.focus = false
        focusCurrent()
        view.forceActiveFocus()
    }

    Rectangle {
        z: 3
        readonly property var place: view.cells[view.renaming]
        visible: view.renaming >= 0 && place !== undefined
        width: Math.max(view.cell.width, Math.min(260, editor.contentWidth + 16))
        height: editor.height + 8
        x: place ? Math.max(0, place.x * view.cell.width + (view.cell.width - width) / 2) : 0
        y: place ? place.y * view.cell.height + 2 + 6 + view.iconSize + 2 : 0
        radius: ShellTokens.radiusButton
        color: "#ffffff"
        border.width: 1
        border.color: ShellTokens.accent
        TextInput {
            id: editor
            property string was: ""
            Accessible.role: Accessible.EditableText
            Accessible.name: was
            x: 8
            y: 4
            width: parent.width - 16
            clip: true
            horizontalAlignment: TextInput.AlignHCenter
            font: ShellTokens.caption
            color: "#1a1a1a"
            selectionColor: ShellTokens.accent
            selectedTextColor: ShellTokens.textOnAccent
            selectByMouse: true
            // What the field does not use (Return, Delete at the end of the
            // name) must not go on to the icons: it would open or trash them.
            Keys.priority: Keys.AfterItem
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Escape)
                    Qt.callLater(view.endRename)
                event.accepted = true
            }
            Keys.onShortcutOverride: event => event.accepted = true
            onAccepted: Qt.callLater(view.commitRename)
            onActiveFocusChanged: if (!activeFocus) view.commitRename()
        }
    }

    // --- keys ------------------------------------------------------------------

    property string typed: ""
    Timer { id: typing; interval: 1000; onTriggered: view.typed = "" }

    function go(x, y, event) {
        if (cells.length === 0)
            return
        const to = Desktop.next(cells, current, x, y)
        if (!cells[to])
            return
        if (event.modifiers & Qt.ShiftModifier) {
            selectRange(anchor < 0 ? to : anchor, to)
            setCurrent(to, anchor < 0)
        } else {
            select(to)
        }
    }

    Keys.onPressed: event => {
        // a key still held from the rename must not open or trash anything
        if (renaming >= 0 || !showIcons
                || (event.isAutoRepeat && [Qt.Key_Return, Qt.Key_Enter, Qt.Key_Delete].includes(event.key)))
            return
        const ctrl = event.modifiers & Qt.ControlModifier
        event.accepted = true
        switch (event.key) {
        case Qt.Key_Left: go(-1, 0, event); return
        case Qt.Key_Right: go(1, 0, event); return
        case Qt.Key_Up: go(0, -1, event); return
        case Qt.Key_Down: go(0, 1, event); return
        case Qt.Key_Return:
        case Qt.Key_Enter:
            if (event.modifiers & Qt.AltModifier) files.openPropertiesDialog()
            else openSelected()
            return
        case Qt.Key_F2: if (files.isSelected(current)) rename(current); return
        case Qt.Key_F5: files.refresh(); return
        case Qt.Key_Escape: files.clearSelection(); return
        case Qt.Key_Delete:
            if (event.modifiers & Qt.ShiftModifier) files.deleteSelected()
            else { files.updateActions(); files.action("trash").trigger() }
            return
        case Qt.Key_Menu:
            if (files.hasSelection()) files.openContextMenu(view, Qt.NoModifier)
            else openMenu(width / 2, height / 2)
            return
        }
        if (ctrl) {
            switch (event.key) {
            case Qt.Key_A: selectRange(0, cells.length - 1); return
            case Qt.Key_C: files.copy(); return
            case Qt.Key_X: files.cut(); return
            case Qt.Key_V: Desktop.coming(screenName); files.updateActions(); files.paste(); return
            case Qt.Key_Z: files.undo(); return
            }
        } else if (event.text.trim() !== "" || (typed !== "" && event.text === " ")) {
            typed += event.text.toLowerCase()
            typing.restart()
            for (let i = 0; i < cells.length; ++i) {
                const item = icons.itemAt(i)
                if (cells[i] && item && item.display.toLowerCase().startsWith(typed)) {
                    select(i)
                    break
                }
            }
            return
        }
        event.accepted = false
    }

    // --- the menu of the desktop itself ----------------------------------------
    // Raye's own when this raye-shell has it, else the files' (New, Paste, Undo)

    property var menu: null
    property bool menuSought: false
    function openMenu(x, y) {
        if (!menuSought) {
            menuSought = true
            const made = Qt.createComponent("org.raye.shell", "DesktopMenu")
            if (made.status === Component.Ready)
                menu = made.createObject(view, { desktop: actions })
        }
        files.updateActions()
        if (!menu) {
            files.openContextMenu(view, Qt.NoModifier)
            return
        }
        actions.sync()
        menu.openAt(view, x, y)
    }

    // what DesktopMenu shows and does
    QtObject {
        id: actions
        property bool ready: false
        property string iconSize
        property bool autoArrange
        property bool showIcons
        property string sortBy
        property bool sortDescending
        property bool canPaste
        property bool canUndo
        property string undoText
        property var newItems: []
        onIconSizeChanged: if (ready && Logic.ICON_SIZES[iconSize]) Desktop.setOption("iconSize", Logic.ICON_SIZES[iconSize])
        onAutoArrangeChanged: if (ready) Desktop.setOption("autoArrange", autoArrange)
        onShowIconsChanged: if (ready) Desktop.setOption("showIcons", showIcons)
        onSortByChanged: if (ready && sortBy !== "") Desktop.setOption("sortBy", sortBy)
        onSortDescendingChanged: if (ready) Desktop.setOption("sortDescending", sortDescending)

        function sync() {
            ready = false
            const o = Desktop.options
            iconSize = Logic.iconSizeName(o.iconSize)
            autoArrange = o.autoArrange
            showIcons = o.showIcons
            sortBy = o.sortBy
            sortDescending = o.sortDescending
            const paste = files.action("paste"), undo = files.action("undo")
            canPaste = !!paste && paste.enabled
            canUndo = !!undo && undo.enabled
            undoText = undo ? undo.text.replace("&", "") : ""
            newItems = Desktop.newItems(files.newMenu)
            ready = true
        }
        function refresh() { files.refresh() }
        function paste() { Desktop.coming(view.screenName); files.paste() }
        function undo() { files.undo() }
        function createNew(id) { Desktop.coming(view.screenName); Desktop.createNew(files.newMenu, id) }
        function openTerminal() { Desktop.openTerminal() }
    }
}
