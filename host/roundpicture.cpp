#include "roundpicture.h"

#include <QFileInfo>
#include <QImageReader>
#include <QNetworkAccessManager>
#include <QPainter>
#include <QQmlEngine>
#include <QQuickWindow>

namespace
{
// enough for the small pictures of the shell on a screen of any scale
constexpr int kLongest = 512;
}

RoundPicture::RoundPicture(QQuickItem *parent)
    : QQuickPaintedItem(parent)
{
}

RoundPicture::~RoundPicture()
{
    stop();
}

void RoundPicture::setSource(const QUrl &source)
{
    if (m_source == source)
        return;
    m_source = source;
    Q_EMIT sourceChanged();
    if (isComponentComplete())
        load();
}

void RoundPicture::setRadius(qreal radius)
{
    if (m_radius == radius)
        return;
    m_radius = radius;
    Q_EMIT radiusChanged();
    update();
}

void RoundPicture::setColor(const QColor &color)
{
    if (m_color == color)
        return;
    m_color = color;
    Q_EMIT colorChanged();
    update();
}

void RoundPicture::componentComplete()
{
    QQuickPaintedItem::componentComplete();
    load();
}

void RoundPicture::setStatus(Status status)
{
    if (m_status == status)
        return;
    m_status = status;
    Q_EMIT statusChanged();
}

void RoundPicture::stop()
{
    if (!m_reply)
        return;
    m_reply->disconnect(this);
    m_reply->abort();
    m_reply->deleteLater();
    m_reply.clear();
}

// files, web addresses (the cover of a song) and data: all come this way
void RoundPicture::load()
{
    stop();
    QQmlEngine *engine = qmlEngine(this);
    if (m_source.isEmpty() || !engine) {
        m_picture = QImage();
        setStatus(Null);
        update();
        return;
    }
    const QUrl url = m_source.isRelative() ? QUrl::fromLocalFile(m_source.path()) : m_source;
    // a pipe, say, would hold up the whole shell
    if (url.isLocalFile() && !QFileInfo(url.toLocalFile()).isFile()) {
        m_picture = QImage();
        setStatus(Error);
        update();
        return;
    }
    setStatus(Loading);
    QNetworkReply *reply = engine->networkAccessManager()->get(QNetworkRequest(url));
    m_reply = reply;
    connect(reply, &QNetworkReply::finished, this, [this, reply] { loaded(reply); });
}

void RoundPicture::loaded(QNetworkReply *reply)
{
    m_reply.clear();
    reply->deleteLater();
    m_picture = QImage();
    if (reply->error() == QNetworkReply::NoError) {
        QImageReader reader(reply);
        reader.setDecideFormatFromContent(true);
        const QSize size = reader.size();
        if (size.isValid() && qMax(size.width(), size.height()) > kLongest)
            reader.setScaledSize(size.scaled(kLongest, kLongest, Qt::KeepAspectRatio).expandedTo(QSize(1, 1)));
        m_picture = reader.read();
    }
    setStatus(m_picture.isNull() ? Error : Ready);
    update();
}

void RoundPicture::paint(QPainter *painter)
{
    const QSize pixels = (size() * (window() ? window()->effectiveDevicePixelRatio() : 1)).toSize();
    if (m_picture.isNull() || pixels.isEmpty())
        return;
    // scaled before it is drawn: the painter alone skips pixels
    QImage fitted = m_picture.scaled(pixels, Qt::KeepAspectRatioByExpanding, Qt::SmoothTransformation);
    fitted = fitted.copy(QRect(QPoint((fitted.width() - pixels.width()) / 2, (fitted.height() - pixels.height()) / 2), pixels));
    QImage whole(pixels, QImage::Format_ARGB32_Premultiplied);
    whole.fill(m_color);
    QPainter(&whole).drawImage(0, 0, fitted);

    QBrush brush(whole);
    brush.setTransform(QTransform::fromScale(width() / pixels.width(), height() / pixels.height()));
    painter->setRenderHint(QPainter::Antialiasing);
    painter->setPen(Qt::NoPen);
    painter->setBrush(brush);
    painter->drawRoundedRect(QRectF(QPointF(), size()), m_radius, m_radius);
}
