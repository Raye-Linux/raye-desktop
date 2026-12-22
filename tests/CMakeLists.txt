add_executable(tst_tasks tst_tasks.cpp ../host/tasks.cpp ../host/tasks.h ../host/core.cpp ../host/core.h
    ../host/appinfo.cpp ../host/appinfo.h)
target_include_directories(tst_tasks PRIVATE ../host)
target_link_libraries(tst_tasks PRIVATE core Qt6::Gui Qt6::Qml Qt6::Test KF6::KIOGui KF6::Service KF6::CoreAddons)
add_test(NAME tasks COMMAND tst_tasks)

add_executable(tst_lastpicture tst_lastpicture.cpp ../host/lastpicture.cpp ../host/lastpicture.h)
target_include_directories(tst_lastpicture PRIVATE ../host)
target_link_libraries(tst_lastpicture PRIVATE Qt6::Qml Qt6::Test)
add_test(NAME lastpicture COMMAND tst_lastpicture)

add_executable(tst_plasmascript tst_plasmascript.cpp ../host/plasmascript.cpp ../host/plasmascript.h)
target_include_directories(tst_plasmascript PRIVATE ../host)
target_link_libraries(tst_plasmascript PRIVATE Qt6::Qml Qt6::Test KF6::ConfigCore)
add_test(NAME plasmascript COMMAND tst_plasmascript)

find_program(QMLTESTRUNNER qmltestrunner HINTS ${QT6_INSTALL_PREFIX}/${QT6_INSTALL_BINS} /usr/lib/qt6/bin REQUIRED)
add_test(NAME shelllogic COMMAND ${QMLTESTRUNNER} -input ${CMAKE_CURRENT_SOURCE_DIR}/tst_shelllogic.qml)

add_test(NAME session COMMAND sh ${CMAKE_CURRENT_SOURCE_DIR}/test_session.sh ${CMAKE_SOURCE_DIR}/data/raye-desktop-session)

# with raye-shell on the building machine: its views and our controller agree
set(RAYE_VIEWS /usr/share/plasma/plasmoids/org.raye.taskbar/contents/ui CACHE PATH "The taskbar views of raye-shell")
if(EXISTS ${RAYE_VIEWS})
    add_test(NAME controller COMMAND python3 ${CMAKE_CURRENT_SOURCE_DIR}/test_controller.py
        ${CMAKE_SOURCE_DIR}/host/qml/TaskController.qml ${RAYE_VIEWS})
endif()
