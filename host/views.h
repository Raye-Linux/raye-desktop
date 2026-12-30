// Where the Raye views the shell reuses are: the files of the installed
// taskbar, Start, quick settings and clock applets, and the wallpaper.
// A compiled applet has no QML on disk: its views are read from its plugin.
// RAYE_PLASMOIDS_DIR points at another folder of applets (the source tree
// in tests).
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QColor>
#include <QDateTime>
#include <QFileSystemWatcher>
#include <QObject>
#include <QQuickWindow>
#include <QSize>
#include <QUrl>
#include <QVariantMap>
#include <qqmlregistration.h>

class Views : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

    // changes when the Plasma desktop's wallpaper settings are written
    Q_PROPERTY(int backgroundRevision READ backgroundRevision NOTIFY backgroundChanged)

public:
    explicit Views(QObject *parent = nullptr);

    // whether a hidden window keeps its drawing memory, to open faster;
    // false also gives back what it has
    Q_INVOKABLE void keepReady(QQuickWindow *window, bool keep) const;
    // The window, or a menu it opened, has the keys
    Q_INVOKABLE static bool hasFocus(const QWindow *window);
    // the distance of a layer surface from the top left corner of its screen;
    // `layer`: LayerShell.Window, whose margins QML cannot write
    Q_INVOKABLE static void setLayerCorner(QObject *layer, const QPoint &corner);
    Q_INVOKABLE static void setLayerMargins(QObject *layer, int top, int bottom);
    // contents/ui/<file> of an applet, empty when it is not installed
    Q_INVOKABLE QUrl url(const QString &applet, const QString &file) const;
    // a file of the Raye on-screen display (raye-shell's shell/osd, linked from
    // raye/desktop/views/osd), empty when it is not installed;
    // RAYE_SHELL_OSD_DIR points at another folder
    Q_INVOKABLE QUrl osd(const QString &file) const;
    // the Raye wallpaper's picture closest to (and not smaller than) size
    Q_INVOKABLE QUrl wallpaper(const QSize &size, const QString &name = QStringLiteral("Raye")) const;
    // what the user picked for the Plasma desktop of this screen:
    // { source, fillMode } for a picture (the still one of an animation),
    // { slides, seconds, shuffle, fillMode } for a slideshow, { color } for a
    // plain colour, empty when there is nothing to follow (no Plasma
    // settings, another kind of wallpaper, a picture that is gone). The
    // revision is only there for a binding to follow it: read on the side,
    // the QML compiler leaves it out
    Q_INVOKABLE QVariantMap background(int screen, const QSize &size, int revision = 0) const;

    // the picture of a slideshow at a step, the same on every screen
    Q_INVOKABLE static QUrl slide(const QStringList &folders, qint64 step, bool shuffle);

    int backgroundRevision() const { return m_revision; }

    static QVariantMap readBackground(const QString &appletsrc, int screen, const QSize &size);
    // in a wallpaper package's contents/images, or a folder of WIDTHxHEIGHT pictures
    static QString pickPicture(const QString &dir, const QSize &size);

Q_SIGNALS:
    void backgroundChanged();

private:
    static QString appletsrc();

    QFileSystemWatcher m_watcher;
    QDateTime m_lastChange;
    int m_revision = 0;
};
