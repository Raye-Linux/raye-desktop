add_executable(tst_tasks tst_tasks.cpp ../host/tasks.cpp ../host/tasks.h ../host/core.cpp ../host/core.h
    ../host/appinfo.cpp ../host/appinfo.h)
target_include_directories(tst_tasks PRIVATE ../host)
target_link_libraries(tst_tasks PRIVATE core Qt6::Gui Qt6::Qml Qt6::Test KF6::Service KF6::CoreAddons)
add_test(NAME tasks COMMAND tst_tasks)
