# raye-desktop: Raye's own desktop shell on KWin (preview).
#   core/   Rust: KWin's windows and desktops, the taskbar's rows
#   host/   C++ and QML: the windows of the shell, on Qt and LayerShellQt
#   data/   the session and its services
# The views (taskbar, Start, quick settings, clock) are not here: they are
# read at run time from the installed raye-shell.

cmake_minimum_required(VERSION 3.22)
project(raye-desktop LANGUAGES C CXX)

set(QT_MIN_VERSION "6.8.0")
set(KF6_MIN_VERSION "6.18.0")
set(PLASMA_MIN_VERSION "6.6.0")

find_package(ECM ${KF6_MIN_VERSION} REQUIRED NO_MODULE)
set(CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
include(KDEInstallDirs6)
include(KDECMakeSettings)
include(KDECompilerSettings NO_POLICY_SCOPE)

find_package(Qt6 ${QT_MIN_VERSION} REQUIRED COMPONENTS Core Gui GuiPrivate Widgets Qml Quick DBus Test)
find_package(KF6 ${KF6_MIN_VERSION} REQUIRED COMPONENTS Config CoreAddons I18n KIO Service WindowSystem)
find_package(Plasma ${PLASMA_MIN_VERSION} REQUIRED)
find_package(Wayland REQUIRED COMPONENTS Client)
find_package(WaylandScanner REQUIRED)
find_package(PlasmaWaylandProtocols REQUIRED)
find_package(LibNotificationManager ${PLASMA_MIN_VERSION} REQUIRED)

set(CORE_DIR ${CMAKE_CURRENT_SOURCE_DIR}/core)
set(CORE_TARGET_DIR ${CMAKE_CURRENT_BINARY_DIR}/cargo)
set(CORE_LIB ${CORE_TARGET_DIR}/release/libraye_desktop_core.a)
set(CARGO_FLAGS "" CACHE STRING "more words for cargo, --frozen in the package build")
add_custom_command(OUTPUT ${CORE_LIB}
    COMMAND cargo build --release --manifest-path ${CORE_DIR}/Cargo.toml --target-dir ${CORE_TARGET_DIR} ${CARGO_FLAGS}
    DEPENDS ${CORE_DIR}/Cargo.toml ${CORE_DIR}/src/lib.rs ${CORE_DIR}/src/link.rs ${CORE_DIR}/src/model.rs
        ${CORE_DIR}/src/icons.rs ${CORE_DIR}/src/tray.rs ${CORE_DIR}/src/tray_model.rs
    USES_TERMINAL VERBATIM)
add_custom_target(core_build DEPENDS ${CORE_LIB})
add_library(core STATIC IMPORTED)
set_target_properties(core PROPERTIES IMPORTED_LOCATION ${CORE_LIB})
add_dependencies(core core_build)

set(QT_QML_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/qml")
set(_qml Shell.qml Panel.qml Wallpaper.qml Flyout.qml TaskController.qml TaskExtras.qml StartPopup.qml
    QuickPopup.qml CentrePopup.qml OsdPopup.qml TrayButton.qml TrayIcon.qml TrayPopup.qml TrayMenu.qml
    DesktopIcons.qml DesktopIcon.qml shelllogic.js)
set(_qml_files "")
foreach(_file IN LISTS _qml)
    set_source_files_properties(host/qml/${_file} PROPERTIES QT_RESOURCE_ALIAS ${_file})
    list(APPEND _qml_files host/qml/${_file})
endforeach()

qt_add_executable(raye-desktop-shell host/main.cpp)
target_include_directories(raye-desktop-shell PRIVATE host)
qt_add_qml_module(raye-desktop-shell
    URI org.raye.desktop
    VERSION 1.0
    RESOURCE_PREFIX /qt/qml
    DEPENDENCIES QtQuick
    SOURCES host/agenda.cpp host/agenda.h host/appinfo.cpp host/appinfo.h host/core.cpp host/core.h host/desktop.cpp host/desktop.h
        host/devices.cpp host/devices.h host/lastpicture.cpp host/lastpicture.h host/raye_desktop_core.h
        host/plasmascript.cpp host/plasmascript.h
        host/shellbus.cpp host/shellbus.h host/taskplaces.cpp host/taskplaces.h host/tasks.cpp host/tasks.h host/tray.cpp host/tray.h host/views.cpp host/views.h
    QML_FILES ${_qml_files})
# bytecode only: Qt 6.10's C++ for calls on Folder View's model (refresh,
# paste, undo from the menu) goes through a null pointer and ends the shell
set_target_properties(raye-desktop-shell PROPERTIES QT_QMLCACHEGEN_ARGUMENTS "--only-bytecode")
ecm_add_wayland_client_protocol(raye-desktop-shell PRIVATE_CODE
    PROTOCOL ${PLASMA_WAYLAND_PROTOCOLS_DIR}/plasma-window-management.xml BASENAME plasma-window-management)
target_link_libraries(raye-desktop-shell PRIVATE core
    Qt6::Gui Qt6::GuiPrivate Qt6::Widgets Qt6::Qml Qt6::Quick Qt6::DBus
    KF6::ConfigCore KF6::CoreAddons KF6::I18n KF6::I18nQml KF6::KIOGui KF6::Service KF6::WindowSystem
    Wayland::Client Plasma::Plasma PW::LibNotificationManager)
target_compile_definitions(raye-desktop-shell PRIVATE RAYE_CALENDAR_TOOL="${KDE_INSTALL_FULL_LIBEXECDIR}/raye-calendar-tool")
install(TARGETS raye-desktop-shell ${KDE_INSTALL_TARGETS_DEFAULT_ARGS})

install(FILES data/org.raye.desktopshell.desktop DESTINATION ${KDE_INSTALL_APPDIR})
install(FILES data/raye-desktop.desktop DESTINATION ${KDE_INSTALL_DATADIR}/wayland-sessions)
install(PROGRAMS data/raye-desktop-session DESTINATION ${KDE_INSTALL_BINDIR})
install(FILES data/raye-desktop-shell.service data/raye-desktop-fallback.service
    DESTINATION ${KDE_INSTALL_SYSTEMDUSERUNITDIR})
install(FILES data/plasma-plasmashell.service.d/raye-desktop.conf
    DESTINATION ${KDE_INSTALL_SYSTEMDUSERUNITDIR}/plasma-plasmashell.service.d)
install(FILES data/raye-taskbar-sync.service.d/raye-desktop.conf
    DESTINATION ${KDE_INSTALL_SYSTEMDUSERUNITDIR}/raye-taskbar-sync.service.d)

ki18n_install(po)

if(BUILD_TESTING)
    add_test(NAME core COMMAND cargo test --release --manifest-path ${CORE_DIR}/Cargo.toml --target-dir ${CORE_TARGET_DIR} ${CARGO_FLAGS})
    add_subdirectory(tests)
endif()
