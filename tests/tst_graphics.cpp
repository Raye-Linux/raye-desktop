// Qt's software drawing is for PCs without 3D only.
#include "graphics.h"

#include <QTemporaryDir>
#include <QTest>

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
};
QTEST_GUILESS_MAIN(GraphicsTest)
#include "tst_graphics.moc"
