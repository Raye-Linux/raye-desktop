add_executable(tst_tasks tst_tasks.cpp ../host/tasks.cpp ../host/tasks.h ../host/core.cpp ../host/core.h
    ../host/appinfo.cpp ../host/appinfo.h)
target_include_directories(tst_tasks PRIVATE ../host)
target_link_libraries(tst_tasks PRIVATE core Qt6::Gui Qt6::Qml Qt6::Test PkgConfig::GIO KF6::CoreAddons)
add_test(NAME tasks COMMAND tst_tasks)

add_executable(tst_lastpicture tst_lastpicture.cpp ../host/lastpicture.cpp ../host/lastpicture.h)
target_include_directories(tst_lastpicture PRIVATE ../host)
target_link_libraries(tst_lastpicture PRIVATE Qt6::Qml Qt6::Test)
add_test(NAME lastpicture COMMAND tst_lastpicture)

add_executable(tst_graphics tst_graphics.cpp ../host/graphics.h ../host/roundpicture.cpp ../host/roundpicture.h)
target_include_directories(tst_graphics PRIVATE ../host)
qt_add_resources(tst_graphics software PREFIX /raye-software BASE ../host/software FILES ../host/software/ShadowedImage.qml)
target_link_libraries(tst_graphics PRIVATE Qt6::Quick Qt6::Test)
add_test(NAME graphics COMMAND tst_graphics)
set_tests_properties(graphics PROPERTIES ENVIRONMENT QT_QPA_PLATFORM=offscreen)
add_test(NAME graphics_scaled COMMAND tst_graphics)
set_tests_properties(graphics_scaled PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_SCALE_FACTOR=2")

add_executable(tst_plasmascript tst_plasmascript.cpp ../host/plasmascript.cpp ../host/plasmascript.h)
target_include_directories(tst_plasmascript PRIVATE ../host)
target_link_libraries(tst_plasmascript PRIVATE Qt6::Qml Qt6::Test KF6::ConfigCore)
add_test(NAME plasmascript COMMAND tst_plasmascript)

add_executable(tst_osdbus tst_osdbus.cpp ../host/shellbus.cpp ../host/shellbus.h ../host/plasmascript.cpp ../host/plasmascript.h)
target_include_directories(tst_osdbus PRIVATE ../host)
target_link_libraries(tst_osdbus PRIVATE Qt6::Qml Qt6::DBus Qt6::Test KF6::ConfigCore KF6::I18n)
add_test(NAME osdbus COMMAND tst_osdbus)

add_executable(tst_sessionend tst_sessionend.cpp ../host/sessionend.cpp ../host/sessionend.h ../host/core.cpp ../host/core.h
    ../host/appinfo.cpp ../host/appinfo.h)
target_include_directories(tst_sessionend PRIVATE ../host)
target_link_libraries(tst_sessionend PRIVATE core Qt6::Gui Qt6::Qml Qt6::DBus Qt6::Test PkgConfig::GIO KF6::CoreAddons KF6::I18n)
add_test(NAME sessionend COMMAND tst_sessionend)

add_executable(tst_agenda tst_agenda.cpp ../host/agenda.cpp ../host/agenda.h)
target_include_directories(tst_agenda PRIVATE ../host)
target_compile_definitions(tst_agenda PRIVATE RAYE_CALENDAR_TOOL="${CMAKE_CURRENT_SOURCE_DIR}/fake-calendar-tool")
target_link_libraries(tst_agenda PRIVATE Qt6::Qml Qt6::Test)
add_test(NAME agenda COMMAND tst_agenda)

find_program(QMLTESTRUNNER qmltestrunner HINTS ${QT6_INSTALL_PREFIX}/${QT6_INSTALL_BINS} /usr/lib/qt6/bin REQUIRED)
add_test(NAME shelllogic COMMAND ${QMLTESTRUNNER} -input ${CMAKE_CURRENT_SOURCE_DIR}/tst_shelllogic.qml)

add_test(NAME session COMMAND sh ${CMAKE_CURRENT_SOURCE_DIR}/test_session.sh ${CMAKE_SOURCE_DIR}/data/raye-desktop-session)
add_test(NAME lock COMMAND sh ${CMAKE_CURRENT_SOURCE_DIR}/test_lock.sh ${CMAKE_SOURCE_DIR}/data/raye-desktop-lock)

# what we use of raye-shell is in the interface we depend on
set(INSTALLED_API /usr/share/raye/shell/desktop-api)
if(NOT EXISTS ${INSTALLED_API})
    set(INSTALLED_API "")
endif()
add_test(NAME shellapi COMMAND python3 ${CMAKE_CURRENT_SOURCE_DIR}/test_shell_api.py ${CMAKE_SOURCE_DIR} ${INSTALLED_API})
add_test(NAME qmlnames COMMAND python3 ${CMAKE_CURRENT_SOURCE_DIR}/test_qml_names.py ${CMAKE_SOURCE_DIR})
add_test(NAME screens COMMAND python3 ${CMAKE_CURRENT_SOURCE_DIR}/test_screens.py ${CMAKE_SOURCE_DIR}/data/raye-desktop-screens)
add_test(NAME screens_trial COMMAND python3 ${CMAKE_CURRENT_SOURCE_DIR}/test_screens_trial.py ${CMAKE_SOURCE_DIR}/data/raye-desktop-screens)
add_test(NAME translations COMMAND python3 ${CMAKE_CURRENT_SOURCE_DIR}/test_translations.py ${CMAKE_SOURCE_DIR})

add_executable(tst_notifications tst_notifications.cpp ../host/notifications.cpp ../host/notifications.h
    ../host/appinfo.cpp ../host/appinfo.h)
target_include_directories(tst_notifications PRIVATE ../host)
set_source_files_properties(../host/compat/notificationmanager/qmldir PROPERTIES QT_RESOURCE_ALIAS org/kde/notificationmanager/qmldir)
qt_add_resources(tst_notifications compat PREFIX /raye-compat FILES ../host/compat/notificationmanager/qmldir)
target_link_libraries(tst_notifications PRIVATE core Qt6::Qml Qt6::DBus Qt6::Test PkgConfig::GIO)
add_test(NAME notifications COMMAND dbus-run-session $<TARGET_FILE:tst_notifications>)
set_tests_properties(notifications PROPERTIES TIMEOUT 30)

add_executable(tst_devices tst_devices.cpp ../host/devices.cpp ../host/devices.h ../host/appinfo.cpp ../host/appinfo.h)
target_include_directories(tst_devices PRIVATE ../host)
target_link_libraries(tst_devices PRIVATE core Qt6::Qml Qt6::DBus Qt6::Test KF6::ConfigCore KF6::CoreAddons KF6::I18n PkgConfig::GIO)
add_test(NAME devices COMMAND tst_devices)
set_tests_properties(devices PROPERTIES ENVIRONMENT "LANGUAGE=en;LC_ALL=C.UTF-8")
