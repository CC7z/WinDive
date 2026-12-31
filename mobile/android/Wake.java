package dev.boru.remote;

import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.URI;
import java.util.Arrays;
import javax.net.ssl.HttpsURLConnection;

final class Wake {
    static URI origin(String url) {
        URI uri = URI.create(url);
        if (!"https".equals(uri.getScheme()) || uri.getHost() == null || uri.getUserInfo() != null
                || uri.getQuery() != null || uri.getFragment() != null || !uri.getPath().matches("/?")) {
            throw new IllegalArgumentException("Yalnızca HTTPS cihaz adresi girin.");
        }
        return uri.resolve("/");
    }

    static byte[] packet(String mac) {
        if (!mac.matches("(?i)([0-9a-f]{2}[:-]){5}[0-9a-f]{2}"))
            throw new IllegalArgumentException("Ethernet MAC adresini kontrol edin.");
        String[] parts = mac.split("[:-]");
        byte[] packet = new byte[102];
        Arrays.fill(packet, 0, 6, (byte) 0xff);
        for (int i = 6; i < packet.length; i++)
            packet[i] = (byte) Integer.parseInt(parts[i % 6], 16);
        if ((packet[6] & 1) != 0 || mac.matches("[0:-]+"))
            throw new IllegalArgumentException("Geçersiz Ethernet adresi.");
        return packet;
    }

    static void local(byte[] packet) throws Exception {
        try (DatagramSocket socket = new DatagramSocket()) {
            socket.setBroadcast(true);
            socket.send(new DatagramPacket(packet, packet.length, InetAddress.getByName("255.255.255.255"), 9));
        }
    }

    static void remote(URI relay, String token) throws Exception {
        if (!token.matches("[A-Za-z0-9_-]{43}"))
            throw new IllegalArgumentException("Uyandırma anahtarı 43 karakter olmalı.");
        HttpsURLConnection conn = (HttpsURLConnection)relay.resolve("/wake").toURL().openConnection();
        try {
            conn.setInstanceFollowRedirects(false);
            conn.setConnectTimeout(6000);
            conn.setReadTimeout(6000);
            conn.setRequestMethod("POST");
            conn.setRequestProperty("Authorization", "Bearer " + token);
            conn.setDoOutput(true);
            conn.setFixedLengthStreamingMode(0);
            conn.getOutputStream().close();
            if (conn.getResponseCode() != 204) throw new java.io.IOException();
        } finally { conn.disconnect(); }
    }
}
