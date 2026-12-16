Forgotten Stars {version} ({platform})
=====================================

A free, non-commercial 3D turn-based strategy game for 2-4 players: hold worlds,
place orders, fight with dice and cards, collect objectives. Play against 1-3 bots
or with friends over the network.

Running
-------
{run}

New to the game? Choose "Tutorial" in the main menu. The rules reference is under
"Rules reference" in the menu and on F1 during a game.

Dedicated server (optional)
---------------------------
The "stars" program in this folder hosts a network table without the game window:

    {server} serve --port 7777 --players 2 --seats open,open --save table.json

Players join with "Network game" -> "Join" in the main menu. The connection is
plain TCP without encryption: play on a local network or through a forwarded port.
"{server} --version" prints the version; it must match the players' game version.

Saves, settings and logs
------------------------
{userdir}
Logs are in the "logs" folder there. If something goes wrong, the game shows a short
message; the details are in logs/godot.log.

Self-check
----------
"{selftest}" plays a whole game with the built-in advisor
and exits with code 0 if it reached the end.

Licence
-------
See LICENSE-NOTE.txt, CREDITS.txt, GODOT_LICENSES.txt and THIRD_PARTY_NOTICES.md.
