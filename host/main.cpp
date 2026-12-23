// raye-desktop-shell: Raye's own desktop shell on KWin, in place of
// plasmashell in the "Raye Desktop (preview)" session. It puts the Raye
// views (the files of the installed raye-shell) in layer-shell windows and
// feeds them from the Rust core.
//
//   raye-desktop-shell                 run the shell
//   raye-desktop-shell --toggle WHAT   start, search, quick, centre
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "core.h"
#include "lastpicture.h"
#include "shellbus.h"
#include "stdioguard.h"

#include <KLocalizedQmlContext>

#include <notificationmanager/server.h>

#include <QCommandLineParser>
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusReply>
#include <QFile>
#include <QApplication>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QTimer>

#include <chrono>
#include <malloc.h>
#include <wayland-client-core.h>

using namespace std::chrono_literals;

namespace
{
int toggle(const QString &what)
{
    QDBusMessage call = QDBusMessage::createMethodCall(QString::fromLatin1(ShellBus::service), QString::fromLatin1(ShellBus::path),
                                                       QStringLiteral("org.raye.Desktop"), QStringLiteral("Toggle"));
    call.setArguments({what});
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

// the sign-in splash goes away when the desktop says it is there
void endSplash()
{
    QDBusMessage call = QDBusMessage::createMethodCall(QStringLiteral("org.kde.KSplash"), QStringLiteral("/KSplash"),
                                                       QStringLiteral("org.kde.KSplash"), QStringLiteral("setStage"));
    call.setArguments({QStringLiteral("desktop")});
    call.setAutoStartService(false);
    QDBusConnection::sessionBus().send(call);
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
    raye_clipboard_open(QFile::encodeName(settings.join(u'\n')).constData(), QFile::encodeName(history).constData());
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
    // Qt pins its Wayland windows to 0,0; KWin places the taskbar's previews
    // where this shell says
    qputenv("QT_WAYLAND_DISABLE_FIXED_POSITIONS", "1");
    // with widgets: the menus, "New" and Properties of the desktop's files
    QApplication app(argc, argv);
    // The name the keys are kept under: the same keys in both desktops, with
    // the user's own changes, and neither desktop keeps one from the other
    app.setApplicationName(QStringLiteral("plasmashell"));
    // KWin reads the interfaces it may use from this entry
    app.setDesktopFileName(QStringLiteral("org.raye.desktopshell"));
    app.setQuitOnLastWindowClosed(false);

    QCommandLineParser parser;
    parser.addHelpOption();
    const QCommandLineOption toggleOption(QStringLiteral("toggle"), QStringLiteral("Open or close a part of the shell."), QStringLiteral("what"));
    parser.addOption(toggleOption);
    parser.process(app);
    if (parser.isSet(toggleOption))
        return toggle(parser.value(toggleOption));

    if (!QDBusConnection::sessionBus().isConnected()) {
        qWarning("raye-desktop-shell: no session bus");
        return 1;
    }
    // Before anything is drawn: two shells would stack two taskbars. Plasma's
    // name too, so plasmashell and this one never run together.
    if (!own(ShellBus::service) || !own(ShellBus::plasmaService)) {
        qWarning("raye-desktop-shell: a desktop shell is already running");
        return 1;
    }

    keepPictureAtCrash(app);

    // Without KWin's window list there is no taskbar: end, and systemd starts
    // the shell again, or Plasma's when that keeps failing.
    if (!Core::self()->isOpen())
        return 1;
    QObject::connect(Core::self(), &Core::ended, &app, [] { QCoreApplication::exit(1); });

    // the notifications of every app come to this shell
    NotificationManager::Server::self().init();

    QQmlApplicationEngine engine;
    KLocalization::setupLocalizedContext(&engine);
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app, [] { QCoreApplication::exit(1); },
                     Qt::QueuedConnection);
    engine.loadFromModule("org.raye.desktop", "Shell");
    // read by now; the apps started from here must not get it
    qunsetenv("QT_WAYLAND_DISABLE_FIXED_POSITIONS");
    endSplash();
    openClipboard();
    trimHeap(app);
    return app.exec();
}
