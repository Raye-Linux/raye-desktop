// Qt's software drawing is for PCs without 3D only.
#include "graphics.h"

#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickView>
#include <QTemporaryDir>
#include <QTest>

#include <sys/stat.h>

class GraphicsTest : public QObject
{
    Q_OBJECT
private Q_SLOTS:
    void answers_data()
    {
        QTest::addColumn<QByteArray>("answer");
        QTest::addColumn<bool>("without");
        QTest::newRow("virtual machine") << QByteArray("OpenGL core profile renderer: llvmpipe (LLVM 22.1.2, 256 bits)\n") << true;
        QTest::newRow("old software") << QByteArray("OpenGL renderer: Software Rasterizer\nEGL driver name: swrast\n") << true;
        QTest::newRow("Intel") << QByteArray("OpenGL core profile renderer: Mesa Intel(R) UHD Graphics 620\n") << false;
        QTest::newRow("AMD, whose driver uses LLVM") << QByteArray("renderer: AMD Radeon RX 6600 (radeonsi, navi23, LLVM 22.1.2)\n") << false;
        QTest::newRow("NVIDIA") << QByteArray("renderer: NVIDIA GeForce RTX 3060/PCIe/SSE2\n") << false;
        QTest::newRow("empty") << QByteArray() << false;
    }
    void answers()
    {
        QFETCH(QByteArray, answer);
        QTemporaryDir dir;
        QFile file(dir.filePath(QStringLiteral("graphics")));
        QVERIFY(file.open(QIODevice::WriteOnly) && file.write(answer) == answer.size());
        file.close();
        QTEST(Graphics::without3d(file.fileName()), "without");
    }
    void noAnswerIsOpenGl()
    {
        QVERIFY(!Graphics::without3d(QStringLiteral("/nowhere/graphics")));
    }
    // the way a view loads it: the picture of an account stays round
    void picturesHaveRoundCorners()
    {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
        QCOMPARE(QQuickWindow::sceneGraphBackend(), QStringLiteral("software"));
        QTemporaryDir dir;
        QImage picture(80, 40, QImage::Format_RGB32);
        picture.fill(Qt::red);
        QVERIFY(picture.save(dir.filePath(QStringLiteral("face.png"))));
        Graphics::WithoutShaders withoutShaders;
        QQuickView view;
        view.engine()->addUrlInterceptor(&withoutShaders);
        view.setColor(Qt::blue);
        view.setInitialProperties({{QStringLiteral("source"), QUrl::fromLocalFile(dir.filePath(QStringLiteral("face.png")))},
                                   {QStringLiteral("radius"), 20},
                                   {QStringLiteral("sourceSize"), QSize(64, 64)},
                                   {QStringLiteral("fillMode"), 2}, // PreserveAspectCrop
                                   {QStringLiteral("width"), 40},
                                   {QStringLiteral("height"), 40}});
        view.setSource(QUrl(QStringLiteral("file:///usr/qml/org/kde/kirigami/primitives/ShadowedImage.qml")));
        QVERIFY2(view.status() == QQuickView::Ready, qPrintable(view.errors().isEmpty() ? QString() : view.errors().first().toString()));
        view.show();
        QVERIFY(QTest::qWaitForWindowExposed(&view));
        QTRY_COMPARE(view.grabWindow().pixelColor(20, 20), QColor(Qt::red));
        QCOMPARE(view.rootObject()->property("status").toInt(), 1);
        const QImage seen = view.grabWindow();
        const int scale = seen.width() / view.width(); // the ratio it says is always 1
        for (const QPoint &edge : {QPoint(20, 1), QPoint(1, 20), QPoint(38, 20), QPoint(20, 38)})
            QCOMPARE(seen.pixelColor(edge * scale), QColor(Qt::red));
        for (const QPoint &corner : {QPoint(1, 1), QPoint(38, 1), QPoint(1, 38), QPoint(38, 38)})
            QCOMPARE(seen.pixelColor(corner * scale), QColor(Qt::blue));

        // the cover of the next song
        picture.fill(Qt::green);
        QVERIFY(picture.save(dir.filePath(QStringLiteral("next.png"))));
        view.rootObject()->setProperty("source", QUrl::fromLocalFile(dir.filePath(QStringLiteral("next.png"))));
        QTRY_COMPARE(view.grabWindow().pixelColor(20, 20), QColor(Qt::green));

        // sharp on a scaled screen: one line of the picture is one line there
        QImage lines(40 * scale, 40 * scale, QImage::Format_RGB32);
        for (int x = 0; x < lines.width(); ++x)
            for (int y = 0; y < lines.height(); ++y)
                lines.setPixelColor(x, y, x % 2 ? Qt::red : Qt::black);
        QVERIFY(lines.save(dir.filePath(QStringLiteral("lines.png"))));
        view.rootObject()->setProperty("source", QUrl::fromLocalFile(dir.filePath(QStringLiteral("lines.png"))));
        QTRY_COMPARE(view.grabWindow().pixelColor(20 * scale + 1, 20 * scale), QColor(Qt::red));
        QCOMPARE(view.grabWindow().pixelColor(20 * scale, 20 * scale), QColor(Qt::black));

        // only files: a pipe would hold up the shell
        const QString pipe = dir.filePath(QStringLiteral("pipe"));
        QCOMPARE(mkfifo(qPrintable(pipe), 0600), 0);
        view.rootObject()->setProperty("source", QUrl::fromLocalFile(pipe));
        QTRY_COMPARE(view.rootObject()->property("status").toInt(), 3);

        // the views show a letter or a note instead, by these numbers of Image
        view.rootObject()->setProperty("source", QUrl(QStringLiteral("file:///nowhere/face.png")));
        QTRY_COMPARE(view.rootObject()->property("status").toInt(), 3);
        view.rootObject()->setProperty("source", QUrl());
        QTRY_COMPARE(view.rootObject()->property("status").toInt(), 0);
    }
};
QTEST_MAIN(GraphicsTest)
#include "tst_graphics.moc"
