package dev.boru.remote;

// Plain JVM smoke test. No Android device or network needed.
public class WakeTest {
    public static void main(String[] args) {
        byte[] packet = Wake.packet("02:04:06:08:0A:0C");
        assert packet.length == 102;
        for (int i = 0; i < packet.length; i++) {
            assert packet[i] == (i < 6 ? -1 : (i % 6 + 1) * 2);
        }
        for (String bad : new String[]{"http://pc", "https://user@pc", "https://pc/a", "https://pc?q=1"}) {
            try {
                Wake.origin(bad);
                throw new AssertionError(bad);
            } catch (IllegalArgumentException expected) {}
        }
        assert Wake.origin("https://pc.name.ts.net").toString().equals("https://pc.name.ts.net/");
        System.out.println("PASS");
    }
}
