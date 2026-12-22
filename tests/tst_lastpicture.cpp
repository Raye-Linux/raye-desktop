// A crashed shell ends at once, its last picture stays until the next shell
// takes it away, and its other connections close.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "lastpicture.h"

#include <QElapsedTimer>
#include <QFile>
#include <QTemporaryDir>
#include <QTest>

#include <csignal>
#include <poll.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/wait.h>

class TestLastPicture : public QObject
{
    Q_OBJECT

    QTemporaryDir dir;
    int display[2], bus[2];

    static bool closed(int fd, int wait)
    {
        pollfd p{fd, POLLIN, 0};
        return poll(&p, 1, wait) == 1 && (p.revents & POLLHUP);
    }
    // a process that crashes, and what the parent sees of it
    int crash(void (*how)())
    {
        const QByteArray file = path();
        const pid_t pid = fork();
        if (pid == 0) {
            const rlimit none{0, 0};
            setrlimit(RLIMIT_CORE, &none);
            ::close(display[0]);
            ::close(bus[0]);
            LastPicture::install(display[1], file.constData());
            how();
            _exit(0);
        }
        int status = 0;
        waitpid(pid, &status, 0);
        return status;
    }
    QByteArray path() const { return QFile::encodeName(dir.filePath(QStringLiteral("picture"))); }
    int holder() const
    {
        QFile f(QString::fromLocal8Bit(path()));
        return f.open(QIODevice::ReadOnly) ? f.readAll().toInt() : 0;
    }

private Q_SLOTS:
    void init()
    {
        QCOMPARE(socketpair(AF_UNIX, SOCK_STREAM, 0, display), 0);
        QCOMPARE(socketpair(AF_UNIX, SOCK_STREAM, 0, bus), 0);
    }
    void cleanup()
    {
        for (const int fd : {display[0], display[1], bus[0], bus[1]})
            ::close(fd);
    }

    void thePictureStaysUntilTheNextShell_data()
    {
        QTest::addColumn<int>("number");
        QTest::newRow("bad pointer") << SIGSEGV;
        QTest::newRow("abort") << SIGABRT;
    }
    void thePictureStaysUntilTheNextShell()
    {
        QFETCH(int, number);
        QElapsedTimer time;
        time.start();
        const int status = crash(number == SIGABRT ? +[] { abort(); } : +[] { int *volatile nowhere = nullptr; *nowhere = 1; });
        QVERIFY(WIFEXITED(status));
        QCOMPARE(WEXITSTATUS(status), 128 + number);
        QVERIFY(time.elapsed() < 1000);

        ::close(display[1]);
        ::close(bus[1]);
        display[1] = bus[1] = -1;
        QVERIFY(closed(bus[0], 2000));
        QVERIFY(!closed(display[0], 300));

        LastPicture::install(-1, path().constData());
        LastPicture next;
        QVERIFY(next.held());
        next.release();
        QTRY_VERIFY(!next.held());
        QVERIFY(closed(display[0], 2000));
        QVERIFY(!QFile::exists(QString::fromLocal8Bit(path())));
    }

    void aSecondCrashKeepsTheFirstPicture()
    {
        crash([] { abort(); });
        const int first = holder();
        QVERIFY(first > 0);
        crash([] { abort(); });
        QCOMPARE(holder(), first);
        LastPicture::install(-1, path().constData());
        LastPicture().release();
    }

    void anotherProcessIsLeftAlone()
    {
        QFile f(QString::fromLocal8Bit(path()));
        QVERIFY(f.open(QIODevice::WriteOnly));
        f.write(QByteArray::number(getpid()));
        f.close();
        LastPicture::install(-1, path().constData());
        QVERIFY(!LastPicture().held());
    }
};

QTEST_GUILESS_MAIN(TestLastPicture)
#include "tst_lastpicture.moc"
