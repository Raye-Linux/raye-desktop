// Signing out closes the windows first, and never over an app that stays.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "sessionend.h"

#include <QFile>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class TestSessionEnd : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void theCallsAreThoseOfPlasma()
    {
        for (const char *call : {"logout()", "logoutAndShutdown()", "logoutAndReboot()", "saveSession()"})
            QVERIFY2(SessionEnd::staticMetaObject.indexOfSlot(call) >= 0, call);
    }

    void thePromptBeginsAtOnce()
    {
        SessionEnd session({[] { return QStringList(); }, [] {}});
        LogoutPrompt prompt(&session);
        QSignalSpy finished(&session, &SessionEnd::finished);
        prompt.promptShutDown();
        QVERIFY(finished.wait(1000));
        QCOMPARE(finished[0][0].value<SessionEnd::How>(), SessionEnd::ShutDown);
    }

    void endsOnceEveryWindowIsClosed()
    {
        QStringList open{u"Files"_s, u"Firefox"_s};
        SessionEnd session({[&] { return open; }, [&] { open.removeFirst(); }}, 5000);
        QSignalSpy finished(&session, &SessionEnd::finished);
        QSignalSpy held(&session, &SessionEnd::held);
        session.logoutAndReboot();
        QVERIFY(!finished.wait(500)); // one is slow
        open.clear();
        QVERIFY(finished.wait(1000));
        QCOMPARE(finished.count(), 1);
        QCOMPARE(finished[0][0].value<SessionEnd::How>(), SessionEnd::Restart);
        QCOMPARE(held.count(), 0);
    }

    void aWindowThatStaysHoldsTheSession()
    {
        SessionEnd session({[] { return QStringList{u"Kate"_s}; }, [] {}}, 400);
        QSignalSpy finished(&session, &SessionEnd::finished);
        QSignalSpy held(&session, &SessionEnd::held);
        session.logout();
        QVERIFY(held.wait(2000));
        QCOMPARE(held[0][1].toStringList(), QStringList{u"Kate"_s});
        QVERIFY(!finished.wait(500));
        QCOMPARE(held.count(), 1);
    }

    // a notify-send that gives its number and is pressed once `press` exists
    void onlyTheLastQuestionCountsAndNotForLong()
    {
        QTemporaryDir dir;
        QFile fake(dir.path() + u"/notify-send"_s);
        QVERIFY(fake.open(QIODevice::WriteOnly));
        fake.write("#!/bin/sh\necho 7\nwhile [ ! -e " + dir.path().toUtf8() + "/press ]; do sleep 0.05; done\necho anyway\n");
        fake.close();
        fake.setPermissions(QFile::ReadOwner | QFile::ExeOwner);
        const QByteArray path = qgetenv("PATH");
        qputenv("PATH", QByteArray(dir.path().toUtf8() + ':' + path));
        const auto press = [&] { return QFile(dir.path() + u"/press"_s).open(QIODevice::WriteOnly); };

        StillOpen still(1500);
        QSignalSpy anyway(&still, &StillOpen::anyway);
        still.ask(SessionEnd::ShutDown, {u"Kate"_s});
        still.ask(SessionEnd::SignOut, {u"Kate"_s});
        QTest::qWait(300);
        QVERIFY(press());
        QVERIFY(anyway.wait(1000));
        QTest::qWait(300);
        QCOMPARE(anyway.count(), 1);
        QCOMPARE(anyway[0][0].value<SessionEnd::How>(), SessionEnd::SignOut);

        QVERIFY(QFile::remove(dir.path() + u"/press"_s));
        still.ask(SessionEnd::Restart, {u"Kate"_s});
        QTest::qWait(1800);
        QVERIFY(press());
        QTest::qWait(400);
        QCOMPARE(anyway.count(), 1); // too late
        qputenv("PATH", path);
    }
};

QTEST_GUILESS_MAIN(TestSessionEnd)
#include "tst_sessionend.moc"
