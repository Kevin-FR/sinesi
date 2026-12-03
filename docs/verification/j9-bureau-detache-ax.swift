import AppKit
import ApplicationServices
import Carbon
import Darwin
import Foundation

struct ProbeError: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

func attribute<T>(_ node: AXUIElement, _ name: String) -> T? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(node, name as CFString, &value) == .success else { return nil }
    return value as? T
}

func labels(_ node: AXUIElement) -> [String] {
    [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute, kAXHelpAttribute]
        .compactMap { attribute(node, $0) }
}

func role(_ node: AXUIElement) -> String? {
    attribute(node, kAXRoleAttribute)
}

func descendants(_ root: AXUIElement) -> [AXUIElement] {
    var result: [AXUIElement] = []
    var pending = [root]
    while let node = pending.popLast(), result.count < 1500 {
        result.append(node)
        let children: [AXUIElement] = attribute(node, kAXChildrenAttribute) ?? []
        pending.append(contentsOf: children.reversed())
    }
    return result
}

func find(_ root: AXUIElement, _ label: String, matchingRole: String? = nil, contains: Bool = false) -> AXUIElement? {
    descendants(root).first { node in
        (matchingRole == nil || role(node) == matchingRole) &&
        labels(node).contains { contains ? $0.contains(label) : $0 == label }
    }
}

func waitFor<T>(_ name: String, seconds: Double = 8, _ take: () -> T?) throws -> T {
    let timeout = Date().addingTimeInterval(seconds)
    repeat {
        if let result = take() { return result }
        RunLoop.current.run(until: Date().addingTimeInterval(0.1))
    } while Date() < timeout
    throw ProbeError("délai dépassé : \(name)")
}

func press(_ node: AXUIElement, _ description: String) throws {
    let result = AXUIElementPerformAction(node, kAXPressAction as CFString)
    guard result == .success else { throw ProbeError("AXPress \(description) : \(result.rawValue)") }
}

func click(_ node: AXUIElement, _ pid: pid_t) throws {
    guard NSWorkspace.shared.frontmostApplication?.processIdentifier == pid else {
        throw ProbeError("Sinesi absent de l’avant-plan")
    }
    var rawPosition: CFTypeRef?
    var rawSize: CFTypeRef?
    guard AXUIElementCopyAttributeValue(node, kAXPositionAttribute as CFString, &rawPosition) == .success,
          AXUIElementCopyAttributeValue(node, kAXSizeAttribute as CFString, &rawSize) == .success else {
        throw ProbeError("dimensions AX inaccessibles")
    }
    var position = CGPoint.zero
    var size = CGSize.zero
    guard AXValueGetValue(rawPosition as! AXValue, .cgPoint, &position),
          AXValueGetValue(rawSize as! AXValue, .cgSize, &size) else {
        throw ProbeError("dimensions AX invalides")
    }
    let center = CGPoint(x: position.x + size.width / 2, y: position.y + size.height / 2)
    print("clic natif au centre AX de l’équipement : \(center)")
    for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
        guard let event = CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: center, mouseButton: .left) else {
            throw ProbeError("création de l’événement souris")
        }
        event.post(tap: .cghidEventTap)
        RunLoop.current.run(until: Date().addingTimeInterval(0.06))
    }
}

func keyboard(_ pid: pid_t, _ key: CGKeyCode, text: String = "") throws {
    guard NSWorkspace.shared.frontmostApplication?.processIdentifier == pid else {
        throw ProbeError("Sinesi absent de l’avant-plan")
    }
    let characters = Array(text.utf16)
    for isDown in [true, false] {
        guard let event = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: isDown) else {
            throw ProbeError("création de l’événement clavier")
        }
        if !characters.isEmpty {
            characters.withUnsafeBufferPointer {
                event.keyboardSetUnicodeString(stringLength: $0.count, unicodeString: $0.baseAddress)
            }
        }
        event.postToPid(pid)
    }
}

func run() throws {
    let args = CommandLine.arguments
    let session = CGSessionCopyCurrentDictionary() as? [String: Any]
    let locked = session?["CGSSessionScreenIsLocked"] as? Bool ?? false
    print("session=\(session != nil), locked=\(locked), AXIsProcessTrusted=\(AXIsProcessTrusted()), CGPreflightPostEventAccess=\(CGPreflightPostEventAccess())")
    if args.count == 2 && args[1] == "--preflight" { return }
    guard args.count == 3 else { throw ProbeError("usage: probe BINARY negative|positive") }
    guard session != nil, !locked, AXIsProcessTrusted(), CGPreflightPostEventAccess() else {
        throw ProbeError("session graphique inaccessible")
    }
    let negative = args[2] == "negative"
    guard negative || args[2] == "positive" else { throw ProbeError("cas inconnu") }

    let project = URL(fileURLWithPath: "fixtures/valid/lan.json")
    let exercise = FileManager.default.temporaryDirectory.appendingPathComponent("sinesi-ax-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: exercise, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: exercise) }
    let fixture = exercise.appendingPathComponent("lan.json")
    try FileManager.default.copyItem(at: project, to: fixture)
    let process = Process()
    process.executableURL = URL(fileURLWithPath: args[1])
    process.arguments = ["-s", "--language", "fr", "--view", "icons", "--", fixture.path]
    process.environment = ProcessInfo.processInfo.environment.merging([
        "SINESI_SETTINGS_PATH": exercise.appendingPathComponent("settings.json").path,
        "SINESI_SESSION_DIR": exercise.appendingPathComponent("sessions").path
    ]) { _, new in new }
    try process.run()
    defer {
        if process.isRunning { process.terminate() }
        process.waitUntilExit()
    }
    let pid = process.processIdentifier
    let application = AXUIElementCreateApplication(pid)
    AXUIElementSetMessagingTimeout(application, 0.6)
    func windows() -> [AXUIElement] { attribute(application, kAXWindowsAttribute) ?? [] }
    let root = try waitFor("fenêtre principale", seconds: 15) {
        if NSWorkspace.shared.frontmostApplication?.processIdentifier != pid {
            _ = NSRunningApplication(processIdentifier: pid)?.activate()
        }
        return windows().first
    }

    _ = try waitFor("avant-plan") {
        NSWorkspace.shared.frontmostApplication?.processIdentifier == pid ? true : nil
    }
    let mode = try waitFor("bouton Tester") { find(root, "Tester · F3") }
    try press(mode, "Tester")
    print("fenêtre principale : Tester activé par AXPress")
    _ = try waitFor("simulation") { find(root, "Un événement") ?? find(root, "Pause") ?? find(root, "Reprendre") }
    let device = try waitFor("équipement Poste A") { find(root, "Équipement Poste A") }
    try click(device, pid)
    let title = "Poste A · 192.168.1.2"
    func desktopWindow() -> AXUIElement? {
        windows().first { labels($0).contains(title) }
    }
    let desktop = try waitFor("fenêtre système \(title)") {
        if let desktop = desktopWindow() { return desktop }
        if let open = find(root, "Ouvrir le bureau") {
            _ = AXUIElementPerformAction(open, kAXPressAction as CFString)
        }
        return nil
    }
    print("fenêtre système : \(title), \(windows().count) fenêtres, \(role(desktop) ?? "?")")
    let routes = ["Accueil", "Catalogue", "Réseau", "Fermer le bureau"]
    let systemClose: AXUIElement? = attribute(desktop, kAXCloseButtonAttribute)
    guard systemClose != nil else { throw ProbeError("bouton de fermeture macOS absent") }
    if negative {
        do {
            _ = try waitFor("publication Accueil", seconds: 3) { find(desktop, "Accueil") }
            throw ProbeError("témoin négatif : le contrôle Accueil a été publié")
        } catch let error as ProbeError where error.description == "délai dépassé : publication Accueil" {
            let nodes = descendants(desktop)
            print("témoin négatif : contrôles absents \(routes.allSatisfy { find(desktop, $0) == nil }); descendants \(nodes.map { role($0) ?? "?" })")
            guard routes.allSatisfy({ find(desktop, $0) == nil }) else {
                throw ProbeError("témoin négatif : contrôle interne présent")
            }
        }
        return
    }

    func node(_ label: String, matchingRole: String? = nil, contains: Bool = false) throws -> AXUIElement {
        do {
            return try waitFor(label) { find(desktop, label, matchingRole: matchingRole, contains: contains) }
        } catch {
            print("descendants disponibles : \(descendants(desktop).map { (role($0) ?? "?", labels($0)) })")
            throw error
        }
    }

    for route in routes {
        let control = try node(route)
        print("contrôle de navigation : \(route) [\(role(control) ?? "?")]")
    }
    _ = try node("Logiciels installés")
    try press(try node("Catalogue"), "Catalogue")
    try press(try node("Installer · Terminal", matchingRole: kAXButtonRole), "Installer · Terminal")
    _ = try node("Ouvrir… · Terminal", matchingRole: kAXButtonRole)
    print("Catalogue : Terminal installé via AXPress")
    try press(try node("Accueil"), "Accueil")
    try press(try node("Ouvrir… · Terminal", matchingRole: kAXButtonRole), "Ouvrir… · Terminal")
    let command = try node("Commande du terminal", matchingRole: kAXTextFieldRole)
    let focus = AXUIElementSetAttributeValue(command, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    guard focus == .success else { throw ProbeError("AXFocused terminal : \(focus.rawValue)") }
    _ = try waitFor("focus AX du champ du terminal") {
        let focused: Bool? = attribute(command, kAXFocusedAttribute)
        return focused == true ? true : nil
    }
    try keyboard(pid, CGKeyCode(kVK_ANSI_I), text: "ipconfig")
    try keyboard(pid, CGKeyCode(kVK_Return))
    _ = try node("192.168.1.2/24", contains: true)
    print("Terminal : champ AXTextField focalisé, ipconfig → 192.168.1.2/24")
    try press(try node("Réseau"), "Réseau")
    let network = try node("Configuration réseau")
    _ = try waitFor("adresse dans la configuration réseau") { find(network, "192.168.1.2/24", contains: true) }
    print("Réseau : Configuration réseau [\(role(network) ?? "?")], descendant 192.168.1.2/24")
    try press(try node("Fermer le bureau"), "Fermer le bureau")
    _ = try waitFor("fermeture du bureau") { desktopWindow() == nil && windows().count == 1 ? true : nil }
    print("Fermeture du bureau par AXPress, une seule fenêtre reste ouverte")
    let reopenedDevice = try waitFor("équipement Poste A après fermeture") { find(root, "Équipement Poste A") }
    try click(reopenedDevice, pid)
    let reopened = try waitFor("fenêtre rouverte") { desktopWindow() }
    _ = try waitFor("nouvel arbre AX du bureau rouvert") { find(reopened, "Accueil") }
    print("Réouverture de la fenêtre et publication du nouvel arbre AX")
    let result = AXUIElementPerformAction(root, kAXRaiseAction as CFString)
    guard result == .success else { throw ProbeError("premier plan de la topologie : \(result.rawValue)") }
    let secondDevice = try waitFor("équipement Portable B") { find(root, "Équipement Portable B") }
    try click(secondDevice, pid)
    let secondTitle = "Portable B · 192.168.1.3"
    let second = try waitFor("seconde fenêtre de poste") {
        windows().first { labels($0).contains(secondTitle) }
    }
    _ = try waitFor("arbres AX des deux bureaux") {
        windows().count == 3 && find(second, "Catalogue") != nil && find(reopened, "Catalogue") != nil ? true : nil
    }
    print("Deux bureaux simultanés : trois fenêtres et des contrôles Catalogue dans les deux arbres AX")
    try press(try waitFor("bouton Fermer du deuxième bureau") { find(second, "Fermer le bureau") }, "Fermer le bureau de Portable B")
    _ = try waitFor("arbre du bureau restant") {
        windows().count == 2 && find(reopened, "Accueil") != nil ? true : nil
    }
    print("Fermeture de Portable B : le bureau de Poste A reste accessible")
}

do { try run() }
catch {
    fputs("\(error)\n", stderr)
    exit(1)
}
