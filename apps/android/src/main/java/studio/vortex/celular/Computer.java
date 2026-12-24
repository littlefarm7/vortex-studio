package studio.vortex.celular;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Inet4Address;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorCompletionService;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;
import javax.net.ssl.HttpsURLConnection;
import javax.net.ssl.SSLContext;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509TrustManager;
import org.json.JSONException;
import org.json.JSONObject;

/** O computador pareado: onde ele está, como reconhecê-lo e a credencial deste celular. */
final class Computer {
    /** O computador removeu este celular. */
    static final class Unpaired extends IOException {
        Unpaired(String message) {
            super(message);
        }
    }

    /** Conteúdo do QR code. */
    static final class Invite {
        final List<String> addresses;
        final String fingerprint;
        final String code;
        final String name;

        private Invite(List<String> addresses, String fingerprint, String code, String name) {
            this.addresses = addresses;
            this.fingerprint = fingerprint;
            this.code = code;
            this.name = name;
        }

        /** Nulo se o texto não for um código de pareamento do Vortex. */
        static Invite read(String text) {
            Uri link = Uri.parse(text == null ? "" : text.trim());
            if (!"vortex".equals(link.getScheme()) || !"parear".equals(link.getHost())) return null;
            String fingerprint = link.getQueryParameter("d");
            String code = link.getQueryParameter("c");
            String where = link.getQueryParameter("e");
            if (fingerprint == null || code == null || where == null) return null;
            if (!fingerprint.matches("[0-9a-f]{64}") || !code.matches("[0-9a-f]{32}")) return null;
            List<String> addresses = new ArrayList<>();
            for (String address : where.split(",")) {
                if (address.matches("[0-9.]{7,15}:[0-9]{1,5}")) addresses.add(address);
            }
            if (addresses.isEmpty()) return null;
            String name = link.getQueryParameter("n");
            return new Invite(addresses, fingerprint, code, name == null || name.isEmpty() ? "Computador" : name);
        }
    }

    private static final int WAIT = 4000;

    private final Context context;
    private final SharedPreferences saved;

    Computer(Context context) {
        this.context = context.getApplicationContext();
        saved = this.context.getSharedPreferences("computador", Context.MODE_PRIVATE);
    }

    boolean isPaired() {
        return saved.contains("credencial");
    }

    String name() {
        return saved.getString("nome", "Computador");
    }

    String credential() {
        return saved.getString("credencial", "");
    }

    String fingerprint() {
        return saved.getString("digital", "");
    }

    private List<String> addresses() {
        String all = saved.getString("enderecos", "");
        return all.isEmpty() ? new ArrayList<>() : new ArrayList<>(Arrays.asList(all.split(",")));
    }

    void forget() {
        saved.edit().clear().commit();
    }

    /** O último endereço que respondeu vem primeiro. */
    private void remember(String address) {
        LinkedHashSet<String> all = new LinkedHashSet<>();
        all.add(address);
        all.addAll(addresses());
        List<String> kept = new ArrayList<>(all).subList(0, Math.min(all.size(), 6));
        saved.edit().putString("enderecos", String.join(",", kept)).apply();
    }

    /** Troca o código do QR por uma credencial. Bloqueia: chamar fora da tela. */
    void pair(Invite invite, String deviceName) throws IOException {
        String address = firstToAnswer(invite.addresses, invite.fingerprint, null);
        if (address == null) {
            throw new IOException("O computador não respondeu. Confira se o celular está no mesmo Wi-Fi que ele e se o firewall do computador permite o Vortex Studio.");
        }
        try {
            JSONObject ask = new JSONObject().put("codigo", invite.code).put("nome", deviceName);
            HttpsURLConnection connection = open(new URL("https://" + address + "/parear"), invite.fingerprint, null);
            connection.setRequestMethod("POST");
            connection.setDoOutput(true);
            connection.setRequestProperty("content-type", "application/json");
            try (OutputStream out = connection.getOutputStream()) {
                out.write(ask.toString().getBytes(StandardCharsets.UTF_8));
            }
            if (connection.getResponseCode() != 200) {
                throw new IOException("Este código não vale mais. Gere outro no computador.");
            }
            String credential = new JSONObject(text(connection.getInputStream())).getString("credencial");
            saved.edit().clear()
                    .putString("credencial", credential)
                    .putString("digital", invite.fingerprint)
                    .putString("nome", invite.name)
                    .putString("enderecos", String.join(",", invite.addresses))
                    .commit();
            remember(address);
        } catch (JSONException e) {
            throw new IOException("O computador deu uma resposta inesperada.", e);
        }
    }

    /**
     * Endereço que responde agora, como {@code https://192.168.0.5:47810}. Se o computador
     * mudou de endereço, procura-o na rede. Nulo se não foi encontrado.
     */
    String find() throws IOException {
        String address = firstToAnswer(addresses(), fingerprint(), credential());
        if (address == null) {
            String moved = search();
            if (moved != null) address = firstToAnswer(Arrays.asList(moved), fingerprint(), credential());
        }
        if (address == null) return null;
        remember(address);
        return "https://" + address;
    }

    /** O que está em andamento no computador. */
    JSONObject state(String base) throws IOException {
        HttpsURLConnection connection = open(new URL(base + "/estado"), fingerprint(), credential());
        if (connection.getResponseCode() == 401) throw new Unpaired("Este celular foi removido no computador.");
        if (connection.getResponseCode() != 200) throw new IOException("Resposta " + connection.getResponseCode());
        try {
            return new JSONObject(text(connection.getInputStream()));
        } catch (JSONException e) {
            throw new IOException(e);
        }
    }

    /** Tenta todos ao mesmo tempo e fica com o primeiro que provar ser o computador. */
    private String firstToAnswer(List<String> addresses, String fingerprint, String credential) throws IOException {
        if (addresses.isEmpty()) return null;
        ExecutorService pool = Executors.newFixedThreadPool(addresses.size());
        try {
            ExecutorCompletionService<String> race = new ExecutorCompletionService<>(pool);
            AtomicBoolean removed = new AtomicBoolean();
            for (String address : addresses) {
                race.submit(() -> {
                    HttpsURLConnection connection = open(new URL("https://" + address + "/estado"), fingerprint, credential);
                    int status = connection.getResponseCode();
                    connection.disconnect();
                    // Sem credencial, 401 é a resposta esperada de um Vortex.
                    if (status == 401 && credential != null) removed.set(true);
                    return status == 200 || status == 401 ? address : null;
                });
            }
            for (int i = 0; i < addresses.size(); i++) {
                try {
                    String address = race.take().get();
                    if (removed.get()) throw new Unpaired("Este celular foi removido no computador. Pareie de novo.");
                    if (address != null) return address;
                } catch (java.util.concurrent.ExecutionException ignored) {
                    // Este endereço não respondeu: outro pode responder.
                }
            }
            return null;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return null;
        } finally {
            pool.shutdownNow();
        }
    }

    HttpsURLConnection open(URL url) throws IOException {
        return open(url, fingerprint(), credential());
    }

    /** Conexão que só aceita o certificado lido no QR code. */
    private static HttpsURLConnection open(URL url, String fingerprint, String credential) throws IOException {
        HttpsURLConnection connection = (HttpsURLConnection) url.openConnection(java.net.Proxy.NO_PROXY);
        try {
            SSLContext tls = SSLContext.getInstance("TLS");
            tls.init(null, new TrustManager[] {new Pinned(fingerprint)}, null);
            connection.setSSLSocketFactory(tls.getSocketFactory());
        } catch (GeneralSecurityException e) {
            throw new IOException(e);
        }
        // O endereço muda com a rede. Quem identifica o computador é o certificado.
        connection.setHostnameVerifier((host, session) -> true);
        connection.setConnectTimeout(WAIT);
        connection.setReadTimeout(WAIT * 4);
        connection.setInstanceFollowRedirects(false);
        connection.setRequestProperty("x-vortex", "1");
        if (credential != null) connection.setRequestProperty("cookie", "vortex=" + credential);
        return connection;
    }

    static boolean matches(X509Certificate certificate, String fingerprint) {
        try {
            byte[] digest = MessageDigest.getInstance("SHA-256").digest(certificate.getEncoded());
            StringBuilder hex = new StringBuilder();
            for (byte b : digest) hex.append(String.format("%02x", b));
            return fingerprint.length() == 64 && MessageDigest.isEqual(
                    hex.toString().getBytes(StandardCharsets.US_ASCII), fingerprint.getBytes(StandardCharsets.US_ASCII));
        } catch (GeneralSecurityException e) {
            return false;
        }
    }

    private static final class Pinned implements X509TrustManager {
        private final String fingerprint;

        Pinned(String fingerprint) {
            this.fingerprint = fingerprint;
        }

        @Override
        public void checkClientTrusted(X509Certificate[] chain, String type) throws CertificateException {
            throw new CertificateException("Não usado");
        }

        @Override
        public void checkServerTrusted(X509Certificate[] chain, String type) throws CertificateException {
            if (chain.length == 0 || !matches(chain[0], fingerprint)) {
                throw new CertificateException("Este não é o computador pareado.");
            }
        }

        @Override
        public X509Certificate[] getAcceptedIssuers() {
            return new X509Certificate[0];
        }
    }

    /** Procura o anúncio do computador na rede por alguns segundos. */
    private String search() {
        NsdManager nsd = context.getSystemService(NsdManager.class);
        if (nsd == null || fingerprint().length() < 16) return null;
        String wanted = "vortex-" + fingerprint().substring(0, 16);
        AtomicReference<String> found = new AtomicReference<>();
        CountDownLatch done = new CountDownLatch(1);
        AtomicBoolean asked = new AtomicBoolean();
        NsdManager.DiscoveryListener listener = new NsdManager.DiscoveryListener() {
            @Override
            public void onServiceFound(NsdServiceInfo service) {
                if (!service.getServiceName().startsWith(wanted) || !asked.compareAndSet(false, true)) return;
                nsd.resolveService(service, new NsdManager.ResolveListener() {
                    @Override
                    public void onServiceResolved(NsdServiceInfo info) {
                        if (info.getHost() instanceof Inet4Address) {
                            found.set(info.getHost().getHostAddress() + ":" + info.getPort());
                        }
                        done.countDown();
                    }

                    @Override
                    public void onResolveFailed(NsdServiceInfo info, int error) {
                        done.countDown();
                    }
                });
            }

            @Override
            public void onStartDiscoveryFailed(String type, int error) {
                done.countDown();
            }

            @Override
            public void onStopDiscoveryFailed(String type, int error) {}

            @Override
            public void onDiscoveryStarted(String type) {}

            @Override
            public void onDiscoveryStopped(String type) {}

            @Override
            public void onServiceLost(NsdServiceInfo service) {}
        };
        try {
            nsd.discoverServices("_vortexstudio._tcp", NsdManager.PROTOCOL_DNS_SD, listener);
            done.await(6, TimeUnit.SECONDS);
            nsd.stopServiceDiscovery(listener);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (RuntimeException ignored) {
            // Sem busca na rede neste aparelho: ficam os endereços conhecidos.
        }
        return found.get();
    }

    private static String text(InputStream in) throws IOException {
        try (InputStream input = in) {
            // readAllBytes só existe a partir do Android 13.
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            for (int n; (n = input.read(buffer)) > 0; ) all.write(buffer, 0, n);
            return new String(all.toByteArray(), StandardCharsets.UTF_8);
        }
    }
}
