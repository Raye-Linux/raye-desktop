// Signing out closes the windows first, and never over an app that stays.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "sessionend.h"

#include <QSignalSpy>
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
};

QTEST_GUILESS_MAIN(TestSessionEnd)
#include "tst_sessionend.moc"
