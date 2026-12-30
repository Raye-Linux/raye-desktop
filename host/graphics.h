// Is there 3D? raye-desktop-lock --graphics asks when the session starts and
// keeps the answer. Without 3D, OpenGL is imitated by the processor: Qt's own
// software drawing takes less than half the memory. It has no shaders: what
// needs one is replaced by a file of host/software.
#pragma once

#include "roundpicture.h"

#include <QFile>
#include <QQmlAbstractUrlInterceptor>
#include <QQmlEngine>
#include <QRegularExpression>
#include <QUrl>

namespace Graphics
{
// `answer`: the file with what eglinfo said. No answer counts as 3D, for
// OpenGL draws everywhere.
inline bool without3d(const QString &answer)
{
    QFile file(answer);
    if (!file.open(QIODevice::ReadOnly))
        return false;
    // the same words as in raye-desktop-lock
    static const QRegularExpression imitated(QStringLiteral("llvmpipe|softpipe|swrast"), QRegularExpression::CaseInsensitiveOption);
    return imitated.match(QString::fromUtf8(file.readAll())).hasMatch();
}

class WithoutShaders : public QQmlAbstractUrlInterceptor
{
public:
    WithoutShaders() { qmlRegisterType<RoundPicture>("org.raye.software", 1, 0, "RoundPicture"); }
    QUrl intercept(const QUrl &url, DataType type) override
    {
        if (type == QmlFile && url.path().endsWith(QLatin1String("/org/kde/kirigami/primitives/ShadowedImage.qml")))
            return QUrl(QStringLiteral("qrc:/raye-software/ShadowedImage.qml"));
        return url;
    }
};
}
