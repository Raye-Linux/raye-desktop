// A picture with round corners for Qt's software drawing, which has none of
// the shaders that Kirigami's ShadowedImage needs (host/software).
#pragma once

#include <QColor>
#include <QImage>
#include <QNetworkReply>
#include <QPointer>
#include <QQuickPaintedItem>
#include <QUrl>

class RoundPicture : public QQuickPaintedItem
{
    Q_OBJECT
    Q_PROPERTY(QUrl source MEMBER m_source WRITE setSource NOTIFY sourceChanged)
    Q_PROPERTY(qreal radius MEMBER m_radius WRITE setRadius NOTIFY radiusChanged)
    Q_PROPERTY(QColor color MEMBER m_color WRITE setColor NOTIFY colorChanged)
    Q_PROPERTY(Status status MEMBER m_status NOTIFY statusChanged)

public:
    // the numbers of QtQuick's Image
    enum Status { Null, Ready, Loading, Error };
    Q_ENUM(Status)

    explicit RoundPicture(QQuickItem *parent = nullptr);
    ~RoundPicture() override;

    void setSource(const QUrl &source);
    void setRadius(qreal radius);
    void setColor(const QColor &color);
    void paint(QPainter *painter) override;

Q_SIGNALS:
    void sourceChanged();
    void radiusChanged();
    void colorChanged();
    void statusChanged();

protected:
    void componentComplete() override;

private:
    void load();
    void stop();
    void loaded(QNetworkReply *reply);
    void setStatus(Status status);

    QUrl m_source;
    qreal m_radius = 0;
    QColor m_color = Qt::white; // under a transparent picture, as in Kirigami
    Status m_status = Null;
    QImage m_picture;
    QPointer<QNetworkReply> m_reply;
};
