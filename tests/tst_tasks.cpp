// The taskbar's model: new rows move and change the old ones, so a button
// keeps its item (and its animation) for as long as it stands for the same app.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "tasks.h"

#include <QAbstractItemModelTester>
#include <QSignalSpy>
#include <QTest>
#include <QTemporaryDir>

using namespace Qt::StringLiterals;

class TestTasks : public QObject
{
    Q_OBJECT

    static QJsonObject row(const QString &key, int windows = 1, const QString &title = {})
    {
        QJsonArray list;
        for (int i = 0; i < windows; ++i)
            list.append(QJsonObject{{"id"_L1, QString(key + QString::number(i))}, {"title"_L1, title}, {"active"_L1, i == 0}, {"pid"_L1, 40 + i}});
        return {{"key"_L1, key}, {"title"_L1, title}, {"appId"_L1, key}, {"desktopId"_L1, QString(key + ".desktop"_L1)},
                {"launcher"_L1, windows == 0}, {"windows"_L1, list}};
    }
    static QStringList keys(const Tasks &t)
    {
        QStringList out;
        for (int i = 0; i < t.rowCount(); ++i)
            out.append(t.data(t.index(i), Tasks::AppId).toString());
        return out;
    }

private Q_SLOTS:
    void desktopIndex()
    {
        QTemporaryDir data;
        QVERIFY(data.isValid());
        const auto old = qgetenv("XDG_DATA_HOME");
        qputenv("XDG_DATA_HOME", data.path().toUtf8());
        QVERIFY(QDir(data.path()).mkdir(u"applications"_s));
        QFile file(data.filePath(u"applications/org.raye.Test.desktop"_s));
        QVERIFY(file.open(QIODevice::WriteOnly));
        file.write("[Desktop Entry]\nType=Application\nName=Raye Test\nIcon=raye-demo\nStartupWMClass=MyRayeWindow\nExec=true\n");
        file.close();
        AppInfo apps;
        const auto entry = apps.forClass(u"myrayewindow"_s);
        QCOMPARE(entry.value(u"id"_s).toString(), u"org.raye.Test.desktop"_s);
        QCOMPARE(entry.value(u"icon"_s).toString(), u"raye-demo"_s);
        QCOMPARE(apps.forDesktopId(u"org.raye.Test"_s), entry);
        QVERIFY(apps.forDesktopId(u"myrayewindow"_s).isEmpty());
        if (old.isNull())
            qunsetenv("XDG_DATA_HOME");
        else
            qputenv("XDG_DATA_HOME", old);
    }
    void rowsFollow()
    {
        Tasks t;
        QAbstractItemModelTester tester(&t, QAbstractItemModelTester::FailureReportingMode::QtTest);
        t.setRows({row(u"a"_s), row(u"b"_s), row(u"c"_s)});
        QCOMPARE(keys(t), (QStringList{u"a"_s, u"b"_s, u"c"_s}));
        t.setRows({row(u"c"_s), row(u"d"_s), row(u"a"_s)});
        QCOMPARE(keys(t), (QStringList{u"c"_s, u"d"_s, u"a"_s}));
        t.setRows({});
        QCOMPARE(t.rowCount(), 0);
    }

    void aTitleChangesOneRowOnly()
    {
        Tasks t;
        t.setRows({row(u"a"_s), row(u"b"_s)});
        QSignalSpy inserted(&t, &Tasks::rowsInserted), removed(&t, &Tasks::rowsRemoved), changed(&t, &Tasks::dataChanged);
        t.setRows({row(u"a"_s), row(u"b"_s, 1, u"new"_s)});
        QCOMPARE(inserted.count() + removed.count(), 0);
        QCOMPARE(changed.count(), 1);
        QCOMPARE(changed.at(0).at(0).toModelIndex().row(), 1);
        const int revision = t.revision();
        t.setRows({row(u"a"_s), row(u"b"_s, 1, u"new"_s)});
        QCOMPARE(t.revision(), revision);
    }

    void theControllersAnswers()
    {
        Tasks t;
        t.setRows({row(u"a"_s, 0), row(u"b"_s, 3)});
        QCOMPARE(t.counts().value(u"grouped"_s).toInt(), 2);
        QCOMPARE(t.counts().value(u"ungrouped"_s).toInt(), 4);
        QVERIFY(t.windowsOf(0).isEmpty());
        QCOMPARE(t.windowsOf(1).size(), 3);
        QCOMPARE(t.windowsOf(1).at(2).toMap().value(u"child"_s).toInt(), 2);
        QCOMPARE(t.data(t.index(1), Tasks::ChildCount).toInt(), 3);
        const QVariantMap task = t.taskAt(1).toMap();
        QCOMPARE(task.value(u"app"_s).toString(), u"b.desktop"_s);
        QCOMPARE(task.value(u"windows"_s).toList().at(2).toMap(), (QVariantMap{{u"id"_s, u"b2"_s}, {u"pid"_s, qint64(42)}, {u"child"_s, 2}}));
        QVERIFY(t.taskAt(0).toMap().value(u"windows"_s).toList().isEmpty());
        QVERIFY(!t.taskAt(2).isValid() && !t.taskAt(-1).isValid());
        QCOMPARE(t.desktopId(7), QString());
        // nothing behind these rows: no crash
        t.activate(0);
        t.close(-1);
        t.cycle(0);
        t.move(-1, 2);
    }

    void aPinIsAskedForNotTaken()
    {
        Tasks t;
        t.setPinned({u"a.desktop"_s});
        t.setRows({row(u"a"_s, 0), row(u"b"_s)});
        QSignalSpy wanted(&t, &Tasks::pinsWanted);
        t.togglePin(1);
        QCOMPARE(wanted.takeFirst().at(0).toStringList(), (QStringList{u"a.desktop"_s, u"b.desktop"_s}));
        QCOMPARE(t.pinned(), QStringList{u"a.desktop"_s});
        t.togglePin(0);
        QCOMPARE(wanted.takeFirst().at(0).toStringList(), QStringList());
    }
};

QTEST_GUILESS_MAIN(TestTasks)
#include "tst_tasks.moc"
