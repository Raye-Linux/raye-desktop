// raye-desktop-shell: Raye's own desktop shell on labwc (wlroots). It puts the Raye
// views (the files of the installed raye-shell) in layer-shell windows and
// feeds them from the Rust core.
//
//   raye-desktop-shell                 run the shell
//   raye-desktop-shell --toggle WHAT         start, search, quick, centre, clipboard, desktop, quicklinks, taskbar, tasks
//   raye-desktop-shell --activate-task N     1..9
//   raye-desktop-shell --osd WHAT            volume, brightness, ...
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "core.h"
#include "graphics.h"
#include "lastpicture.h"
#include "sessionend.h"
#include "shellbus.h"
#include "stdioguard.h"

#include <KLocalizedQmlContext>

#include "notifications.h"

#include <QCommandLineParser>
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusReply>
#include <QFile>
#include <QApplication>
#include <QProcess>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QStyleHints>
#include <QTimer>

#include <chrono>
#include <malloc.h>
#include <wayland-client-core.h>

using namespace std::chrono_literals;

namespace
{
int callShell(const QString &method, const QVariantList &args)
{
    QDBusMessage call = QDBusMessage::createMethodCall(QString::fromLatin1(ShellBus::service), QString::fromLatin1(ShellBus::path),
                                                       QStringLiteral("org.raye.Desktop"), method);
    call.setArguments(args);
    const QDBusMessage reply = QDBusConnection::sessionBus().call(call, QDBus::Block, 2000);
    if (reply.type() != QDBusMessage::ErrorMessage)
        return 0;
    qWarning("raye-desktop-shell: the shell is not running (%s)", qPrintable(reply.errorMessage()));
    return 1;
}

bool own(const char *name)
{
    const QDBusReply<QDBusConnectionInterface::RegisterServiceReply> reply = QDBusConnection::sessionBus().interface()->registerService(
        QString::fromLatin1(name), QDBusConnectionInterface::DontQueueService, QDBusConnectionInterface::DontAllowReplacement);
    return reply.isValid() && reply.value() == QDBusConnectionInterface::ServiceRegistered;
}

// a crash keeps the last picture on the screen until the next shell is there
void keepPictureAtCrash(const QGuiApplication &app)
{
    const auto *wayland = app.nativeInterface<QNativeInterface::QWaylandApplication>();
    const QString folder = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (wayland && !folder.isEmpty())
        LastPicture::install(wl_display_get_fd(wayland->display()), QFile::encodeName(folder + QStringLiteral("/raye-desktop-picture")).constData());
}

// the clipboard's history (Win+V), with the settings Raye Settings writes
void openClipboard()
{
    QStringList settings;
    for (const QString &folder : QStandardPaths::standardLocations(QStandardPaths::GenericConfigLocation))
        settings.prepend(folder + QStringLiteral("/klipperrc"));
    const QString history = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QStringLiteral("/raye/clipboard.json");
    Core::self()->openClipboard(QFile::encodeName(settings.join(u'\n')), QFile::encodeName(history));
}

// Win+V and Win+. close when something else gets the keys, as in Windows: the
// panel leaves them to the window it pastes into and cannot see it itself
void closeInputPanel(QGuiApplication &app)
{
    const auto close = [] {
        auto dismiss = QDBusMessage::createMethodCall(QStringLiteral("org.raye.InputPanel"), QStringLiteral("/InputPanel"),
                                                      QStringLiteral("org.raye.InputPanel"), QStringLiteral("dismiss"));
        dismiss.setAutoStartService(false);
        QDBusConnection::sessionBus().send(dismiss);
    };
    QObject::connect(Core::self(), &Core::changed, &app, [close, last = QString()]() mutable {
        const QString front = Core::self()->front();
        if (front.isEmpty() || front == last)
            return; // none has them for a moment: the panel's own search, say
        last = front;
        close();
    });
    // the desktop, Start and the other parts of the shell
    QObject::connect(&app, &QGuiApplication::focusWindowChanged, &app, [close](QWindow *window) {
        if (window)
            close();
    });
}

// what starting up, popups and menus leave behind goes back to the system
void trimHeap(QCoreApplication &app)
{
    auto *timer = new QTimer(&app);
    QObject::connect(timer, &QTimer::timeout, timer, [timer] {
        malloc_trim(0);
        timer->start(10min);
    });
    timer->start(60s);
}
}

int main(int argc, char **argv)
{
    // apps started from here inherit these; a closed one stops Electron apps
    RayeStdio::mend();
    // Qt pins its Wayland windows to 0,0; labwc places the taskbar's previews
    // where this shell says
    qputenv("QT_WAYLAND_DISABLE_FIXED_POSITIONS", "1");
    // with widgets: the menus, "New" and Properties of the desktop's files
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("raye-desktop-shell"));
    app.setDesktopFileName(QStringLiteral("org.raye.desktopshell"));
    app.setQuitOnLastWindowClosed(false);
    // nor when a job ends while there is no screen, and so no window: a text
    // console, the only screen unplugged
    app.setQuitLockEnabled(false);

    QCommandLineParser parser;
    parser.addHelpOption();
    const QCommandLineOption toggleOption(QStringLiteral("toggle"), QStringLiteral("Open or close a part of the shell."), QStringLiteral("what"));
    const QCommandLineOption taskOption(QStringLiteral("activate-task"), QStringLiteral("Activate taskbar entry (1..9)."), QStringLiteral("index"));
    const QCommandLineOption osdOption(QStringLiteral("osd"), QStringLiteral("Show on-screen display."), QStringLiteral("what"));
    parser.addOption(toggleOption);
    parser.addOption(taskOption);
    parser.addOption(osdOption);
    parser.process(app);
    if (parser.isSet(toggleOption))
        return callShell(QStringLiteral("Toggle"), {parser.value(toggleOption)});
    if (parser.isSet(taskOption)) {
        bool ok = false;
        const int idx = parser.value(taskOption).toInt(&ok);
        if (!ok || idx < 1 || idx > 9) {
            qWarning("raye-desktop-shell: --activate-task expects 1..9");
            return 1;
        }
        return callShell(QStringLiteral("ActivateTask"), {idx - 1});
    }
    if (parser.isSet(osdOption))
        return callShell(QStringLiteral("Osd"), {parser.value(osdOption)});

    if (!QDBusConnection::sessionBus().isConnected()) {
        qWarning("raye-desktop-shell: no session bus");
        return 1;
    }
    if (!own(ShellBus::service)) {
        qWarning("raye-desktop-shell: a desktop shell is already running");
        return 1;
    }
    // Optional compatibility bus name for tools expecting org.kde.plasmashell
    own(ShellBus::plasmaService);
    own(ScreenSaverBus::service);
    own(SessionEnd::service);
    own(LogoutPrompt::service);

    keepPictureAtCrash(app);

    // Without the compositor window list there is no taskbar: end, and systemd starts
    // the shell again.
    if (!Core::self()->isOpen())
        return 1;
    QObject::connect(Core::self(), &Core::ended, &app, [] { QCoreApplication::exit(1); });

    // the notifications of every app come to this shell
    Notifications::self();
    SessionEnd::serve(&app);

    // here and not with QT_QUICK_BACKEND, which the apps started from here
    // would get too; setting it by hand still counts
    if (!qEnvironmentVariableIsSet("QT_QUICK_BACKEND")
        && Graphics::without3d(qEnvironmentVariable("XDG_RUNTIME_DIR") + QStringLiteral("/raye-desktop/graphics")))
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);

    Graphics::WithoutShaders withoutShaders; // outlives the engine
    QQmlApplicationEngine engine;
    if (QQuickWindow::sceneGraphBackend() == QLatin1String("software"))
        engine.addUrlInterceptor(&withoutShaders);
    Notifications::registerViewAdapters(engine);
    KLocalization::setupLocalizedContext(&engine);
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app, [] { QCoreApplication::exit(1); },
                     Qt::QueuedConnection);
    engine.loadFromModule("org.raye.desktop", "Shell");
    // read by now; the apps started from here must not get it
    qunsetenv("QT_WAYLAND_DISABLE_FIXED_POSITIONS");
    // the window frames follow the day and night look of the apps
    QObject::connect(QGuiApplication::styleHints(), &QStyleHints::colorSchemeChanged, &app, [] {
        QProcess::startDetached(QStringLiteral("raye-desktop-session"), {QStringLiteral("--refresh")});
    });
    // a screen that is plugged in gets its size and place too, once labwc has
    // it; when one goes, one that was off may be the only one left
    QTimer plugged;
    plugged.setSingleShot(true);
    plugged.setInterval(500ms);
    QObject::connect(&plugged, &QTimer::timeout, [] { QProcess::startDetached(QStringLiteral("raye-desktop-screens"), {}); });
    QObject::connect(&app, &QGuiApplication::screenAdded, &plugged, qOverload<>(&QTimer::start));
    QObject::connect(&app, &QGuiApplication::screenRemoved, &plugged, qOverload<>(&QTimer::start));
    openClipboard();
    closeInputPanel(app);
    trimHeap(app);
    return app.exec();
}
