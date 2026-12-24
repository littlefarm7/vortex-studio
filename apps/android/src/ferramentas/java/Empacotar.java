import com.android.apksig.ApkSigner;
import com.android.apksig.ApkVerifier;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.nio.file.Files;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.cert.X509Certificate;
import java.util.List;
import java.util.zip.CRC32;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipOutputStream;

/** Junta recursos e código, assina e confere o APK. */
public final class Empacotar {
    /** recursos.apk pasta-do-dex saida.apk chave.p12. A senha vem de VORTEX_ANDROID_SENHA. */
    public static void main(String[] args) throws Exception {
        File joined = new File(args[2] + ".tmp");
        try (ZipFile resources = new ZipFile(args[0]); ZipOutputStream out = new ZipOutputStream(new FileOutputStream(joined))) {
            for (ZipEntry entry : (Iterable<ZipEntry>) resources.stream().map(e -> (ZipEntry) e)::iterator) {
                add(out, entry.getName(), resources.getInputStream(entry).readAllBytes(), entry.getMethod() == ZipEntry.STORED);
            }
            for (File dex : new File(args[1]).listFiles((d, n) -> n.endsWith(".dex"))) {
                add(out, dex.getName(), Files.readAllBytes(dex.toPath()), false);
            }
        }
        char[] password = System.getenv("VORTEX_ANDROID_SENHA").toCharArray();
        KeyStore store = KeyStore.getInstance("PKCS12");
        try (FileInputStream in = new FileInputStream(args[3])) {
            store.load(in, password);
        }
        String alias = store.aliases().nextElement();
        File signed = new File(args[2]);
        new ApkSigner.Builder(List.of(new ApkSigner.SignerConfig.Builder("vortex",
                        (PrivateKey) store.getKey(alias, password), List.of((X509Certificate) store.getCertificate(alias))).build()))
                .setInputApk(joined).setOutputApk(signed)
                .setV1SigningEnabled(false).setV2SigningEnabled(true).setV3SigningEnabled(true)
                .setMinSdkVersion(29).build().sign();
        Files.delete(joined.toPath());
        ApkVerifier.Result result = new ApkVerifier.Builder(signed).build().verify();
        if (!result.isVerified()) throw new IllegalStateException("Assinatura inválida: " + result.getAllErrors());
        System.out.println("APK assinado e conferido: " + signed + " (" + signed.length() / 1024 + " KB)");
    }

    private static void add(ZipOutputStream out, String name, byte[] data, boolean stored) throws Exception {
        ZipEntry entry = new ZipEntry(name);
        entry.setTime(315532800000L); // Mesma data sempre: o pacote só muda se o conteúdo mudar.
        if (stored) {
            CRC32 crc = new CRC32();
            crc.update(data);
            entry.setMethod(ZipEntry.STORED);
            entry.setSize(data.length);
            entry.setCrc(crc.getValue());
        }
        out.putNextEntry(entry);
        out.write(data);
        out.closeEntry();
    }
}
