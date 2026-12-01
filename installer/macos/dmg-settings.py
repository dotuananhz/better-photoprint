# Layout of the disk image window, for dmgbuild (https://dmgbuild.readthedocs.io).
# Written by build-dmg.sh: dmgbuild -s dmg-settings.py -D app=<path to .app> "Better PhotoPrint" out.dmg
# dmgbuild writes Finder's view settings itself, so this works on CI without a Finder session.
import os

app = defines["app"]  # noqa: F821 (provided by dmgbuild)
app_name = os.path.basename(app)

format = "UDZO"
filesystem = "HFS+"
files = [app]
symlinks = {"Applications": "/Applications"}
# The volume shows the app's icon when mounted.
icon = os.path.join(app, "Contents", "Resources", "AppIcon.icns")

# A plain window: no toolbar, sidebar or status bar; the app on the left and an
# Applications shortcut on the right, so installing is one drag.
background = "#ffffff"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
window_rect = ((200, 120), (640, 400))
default_view = "icon-view"
arrange_by = None
icon_size = 128
text_size = 14
icon_locations = {
    app_name: (170, 180),
    "Applications": (470, 180),
}
