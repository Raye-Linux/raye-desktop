// A crash without a black screen. The kernel keeps a crashed process for as
// long as its crash file takes to write (3 seconds and more), and its windows
// go when it does. So at a crash:
//   - a copy of the process writes the crash file,
//   - a second copy only keeps the connection to the window manager open, and
//     with it the last picture,
//   - the process itself ends at once, and systemd starts the next shell,
//     which takes the picture away when its own taskbar is drawn.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <qqmlregistration.h>

class LastPicture : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    // the picture of a crashed shell is still on the screen
    Q_PROPERTY(bool held READ held NOTIFY heldChanged)

public:
    // the name of the process that keeps the picture (15 letters at most)
    static constexpr const char *processName = "raye-lastpic";
    // it ends by itself after this many seconds
    static constexpr unsigned longest = 8;

    explicit LastPicture(QObject *parent = nullptr);

    // From now on, a crash of this process keeps the connection `display`
    // open, in a process whose number goes to `file`. A picture already kept
    // stays the one that is shown.
    static void install(int display, const char *file);

    bool held() const;
    Q_INVOKABLE void release();

Q_SIGNALS:
    void heldChanged();

private:
    bool m_held;
};
