#!/usr/bin/env python3
"""Outil de recette : lit l'arbre AT-SPI de sns-desktop et clique au centre d'un nœud via xdotool.

usage: at.py dump [filtre]        -- liste rôle, nom, extents écran
       at.py click NOM [index]    -- xdotool mousemove + click au centre du nœud nommé
       at.py has NOM              -- code 0 si un nœud porte ce nom
"""
import subprocess
import sys

import pyatspi


def app():
    desktop = pyatspi.Registry.getDesktop(0)
    for a in desktop:
        if a is not None and "sns-desktop" in (a.name or "").lower() or (a and a.name == "Sinesi"):
            return a
    for a in desktop:
        if a is not None:
            return a
    raise SystemExit("aucune application AT-SPI")


def walk(node, depth=0):
    yield depth, node
    for i in range(node.childCount):
        child = node.getChildAtIndex(i)
        if child is not None:
            yield from walk(child, depth + 1)


def extents(node):
    try:
        e = node.queryComponent().getExtents(pyatspi.DESKTOP_COORDS)
        return e.x, e.y, e.width, e.height
    except Exception:
        return None


def main():
    cmd = sys.argv[1]
    root = app()
    if cmd == "dump":
        flt = sys.argv[2].lower() if len(sys.argv) > 2 else ""
        for depth, node in walk(root):
            name = node.name or ""
            if flt and flt not in name.lower():
                continue
            print(f"{'  ' * min(depth, 12)}{node.getRoleName()} | {name!r} | {extents(node)}")
    elif cmd in ("click", "has", "dbl"):
        name = sys.argv[2]
        index = int(sys.argv[3]) if len(sys.argv) > 3 else 0
        nodes = [n for _, n in walk(root) if (n.name or "") == name]
        if cmd == "has":
            sys.exit(0 if nodes else 1)
        if len(nodes) <= index:
            raise SystemExit(f"introuvable : {name!r}")
        x, y, w, h = extents(nodes[index])
        cx, cy = x + w // 2, y + h // 2
        clicks = ["click", "--repeat", "2", "1"] if cmd == "dbl" else ["click", "1"]
        subprocess.run(["xdotool", "mousemove", str(cx), str(cy)], check=True)
        subprocess.run(["xdotool", *clicks], check=True)
        print(f"clic {name!r} @ {cx},{cy}")


if __name__ == "__main__":
    main()
