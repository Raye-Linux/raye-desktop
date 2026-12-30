// Kirigami's ShadowedImage rounds its corners with a shader, which Qt's
// software drawing does not have: the round picture of an account was square.
// The part of it Raye's views use: no shadow, no border, always cropped.
import QtQuick
import org.raye.software

RoundPicture {
    property int fillMode: Image.PreserveAspectCrop
    property bool asynchronous: true
    property size sourceSize
}
