#!/usr/bin/python3
"""Draws data/lock/plain-*.png, what swaylock shows on a PC without 3D: one sentence
over the place of its indicator. Run it again after a change of the words.
Needs python3-pil and fonts-inter."""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

SIZE = (2560, 1440)
NIGHT = "#111114"  # the ground of Raye's wallpaper
FONT = "/usr/share/fonts/opentype/inter/Inter-%s.otf"
WORDS = {
    "en": ("Raye is locked.", "Type your password."),
    "fr": ("Raye est verrouillé.", "Tapez votre mot de passe."),
    # Not yet checked by people who speak them (2026-12), please review.
    "de": ("Raye ist gesperrt.", "Geben Sie Ihr Kennwort ein."),
    "es": ("Raye está bloqueado.", "Escriba su contraseña."),
    "hu": ("A Raye zárolva van.", "Írja be a jelszavát."),
    "it": ("Raye è bloccato.", "Digita la tua password."),
    "pt": ("O Raye está bloqueado.", "Digite sua senha."),
    "ru": ("Raye заблокирован.", "Введите пароль."),
    "uk": ("Raye заблоковано.", "Введіть пароль."),
}


def picture(title, line):
    image = Image.new("RGB", SIZE, NIGHT)
    draw = ImageDraw.Draw(image)
    middle = SIZE[0] // 2
    draw.text((middle, 480), title, "#f3eaff", ImageFont.truetype(FONT % "SemiBold", 64), "mm")
    draw.text((middle, 562), line, "#b9a8d6", ImageFont.truetype(FONT % "Regular", 38), "mm")
    return image.quantize(32)


for language, words in WORDS.items():
    picture(*words).save(Path(__file__).parent.parent / f"data/lock/plain-{language}.png", optimize=True)
