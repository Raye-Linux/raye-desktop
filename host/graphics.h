// Is there 3D? raye-desktop-lock --graphics asks when the session starts and
// keeps the answer. Without 3D, OpenGL is imitated by the processor: Qt's own
// software drawing looks the same here, in less than half the memory.
#pragma once

#include <QFile>
#include <QRegularExpression>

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
}
