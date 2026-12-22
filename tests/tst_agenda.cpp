// SPDX-License-Identifier: GPL-3.0-or-later

#include "agenda.h"

#include <QSignalSpy>
#include <QTest>

using namespace Qt::StringLiterals;

class TestAgenda : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    // the month left behind answers after the one shown: it must not win
    void theLastMonthWins()
    {
        Agenda agenda;
        QSignalSpy ready(&agenda, &Agenda::ready);
        agenda.ask(u"2026-11-01"_s, u"2026-11-30"_s);
        agenda.ask(u"2026-12-01"_s, u"2026-12-31"_s);
        QVERIFY(ready.wait(5000));
        QTest::qWait(900);
        QCOMPARE(ready.count(), 1);
        QCOMPARE(ready.first().first().toString(), u"[\"2026-12-01\"]"_s);
    }
};

QTEST_GUILESS_MAIN(TestAgenda)
#include "tst_agenda.moc"
