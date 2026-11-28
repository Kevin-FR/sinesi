import filius.hardware.Kabel;
import filius.hardware.NetzwerkInterface;
import filius.hardware.Port;
import filius.hardware.Verbindung;
import filius.hardware.knoten.Rechner;
import filius.hardware.knoten.Switch;
import filius.software.netzzugangsschicht.EthernetFrame;
import filius.software.system.InternetKnotenBetriebssystem;
import filius.software.vermittlungsschicht.ArpPaket;

import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Set;

class FiliusTriangle {
    private static final String BROADCAST = "FF:FF:FF:FF:FF:FF";
    private static final String SOURCE_MAC = "02:00:00:00:00:01";
    private static final String SOURCE_IP = "192.0.2.1";
    private static final String TARGET_IP = "192.0.2.254";
    private static final long OBSERVATION_MS = 1200;
    private static final long INITIAL_TIMEOUT_MS = 5000;

    public static void main(String[] args) {
        try {
            run(args[0]);
            System.exit(0);
        } catch (Throwable failure) {
            failure.printStackTrace();
            System.exit(1);
        }
    }

    private static void run(String topology) throws InterruptedException {
        require(topology.equals("ouvert") || topology.equals("ferme"), "Topologie inconnue");
        boolean closed = topology.equals("ferme");
        Switch a = new Switch();
        Switch b = new Switch();
        Switch c = new Switch();
        a.setzeAnzahlAnschluesse(3);
        b.setzeAnzahlAnschluesse(2);
        c.setzeAnzahlAnschluesse(3);

        Rechner sender = new Rechner();
        NetzwerkInterface nic = sender.getNetzwerkInterfaces().get(0);
        nic.setMac(SOURCE_MAC);
        nic.setIp(SOURCE_IP);
        Port inputAtSender = nic.getPort();
        Port inputAtSink = new Port();

        Verbindung.setDrop(false);
        Verbindung.setzeVerzoegerungsFaktor(10);
        new Kabel(inputAtSender, a.getAnschluesse().get(0));
        new Kabel(a.getAnschluesse().get(1), b.getAnschluesse().get(0));
        new Kabel(b.getAnschluesse().get(1), c.getAnschluesse().get(0));
        new Kabel(c.getAnschluesse().get(1), inputAtSink);
        if (closed) {
            new Kabel(c.getAnschluesse().get(2), a.getAnschluesse().get(2));
        }
        for (Switch node : List.of(a, b, c)) {
            node.getSystemSoftware().starten();
        }
        var system = (InternetKnotenBetriebssystem) sender.getSystemSoftware();
        var request = system.holeARP().sendArpRequest(SOURCE_MAC, SOURCE_IP, BROADCAST, TARGET_IP, nic);
        var reference = new EthernetFrame(request, SOURCE_MAC, BROADCAST, EthernetFrame.ARP);
        System.out.printf("%s : 1 requete ARP (numero %d), delai par lien %d ms%n",
                topology, request.getArpPacketNumber(), Verbindung.holeVerzoegerung());

        long deadline = System.nanoTime() + INITIAL_TIMEOUT_MS * 1_000_000;
        int minimumAtSink = closed ? 4 : 1;
        int minimumAtSender = closed ? 4 : 0;
        Sample first = sample(inputAtSender, inputAtSink, reference);
        while (first.sender() < minimumAtSender || first.sink() < minimumAtSink) {
            require(System.nanoTime() < deadline, "Livraison initiale attendue absente : " + first);
            Thread.sleep(25);
            first = sample(inputAtSender, inputAtSink, reference);
        }

        Thread.sleep(OBSERVATION_MS);
        Sample last = sample(inputAtSender, inputAtSink, reference);
        System.out.printf("  1er releve : retour emetteur=%d, reception sonde=%d%n", first.sender(), first.sink());
        System.out.printf("  +%d ms : retour emetteur=%d, reception sonde=%d%n",
                OBSERVATION_MS, last.sender(), last.sink());
        if (closed) {
            require(last.sender() > first.sender() && last.sink() > first.sink(),
                    "La circulation attendue ne se poursuit pas");
        } else {
            require(first.equals(new Sample(0, 1)) && last.equals(first),
                    "Une reception unique et aucun retour sont attendus sur la chaine");
        }
        System.out.println("  PASS (contenu ARP identique et objets distincts)");
    }

    private static Sample sample(Port sender, Port sink, EthernetFrame reference) {
        Set<EthernetFrame> identities = Collections.newSetFromMap(new IdentityHashMap<>());
        return new Sample(count(sender, reference, identities), count(sink, reference, identities));
    }

    private static int count(Port port, EthernetFrame reference, Set<EthernetFrame> identities) {
        var buffer = port.holeEingangsPuffer();
        synchronized (buffer) {
            for (EthernetFrame frame : buffer) {
                require(frame.sameContent(reference) && frame.toString().equals(reference.toString()),
                        "Le contenu de la trame recue differe de la requete emise");
                require(frame.getDaten() != reference.getDaten() && identities.add(frame),
                        "La trame recue doit etre un nouvel objet et porter une copie de la requete");
            }
            return buffer.size();
        }
    }

    private static void require(boolean condition, String context) {
        if (!condition) {
            throw new AssertionError(context);
        }
    }

    private record Sample(int sender, int sink) {}
}
