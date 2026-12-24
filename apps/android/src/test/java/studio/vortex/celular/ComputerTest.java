package studio.vortex.celular;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;
import static org.robolectric.Shadows.shadowOf;

import android.app.AlertDialog;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.net.Uri;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.MimeTypeMap;
import android.webkit.WebView;
import android.widget.TextView;
import com.google.zxing.BarcodeFormat;
import com.google.zxing.common.BitMatrix;
import com.google.zxing.qrcode.QRCodeWriter;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicReference;
import org.json.JSONObject;
import org.junit.Assume;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;
import org.robolectric.shadows.ShadowAlertDialog;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 34, qualifiers = "w393dp-h852dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class ComputerTest {
    private static final String DIGITAL = "ab".repeat(32);
    private static final String LINK = "vortex://parear?e=192.168.0.5:47810,10.0.0.2:47810&d=" + DIGITAL + "&c=" + "0f".repeat(16) + "&n=Meu%20PC";

    @Test
    public void oConviteÉLidoEConferido() {
        Computer.Invite invite = Computer.Invite.read(" " + LINK + "\n");
        assertEquals(Arrays.asList("192.168.0.5:47810", "10.0.0.2:47810"), invite.addresses);
        assertEquals("Meu PC", invite.name);
        for (String bad : new String[] {
            null, "", "https://exemplo.com", "vortex://outra?e=1", LINK.replace(DIGITAL, "ab"),
            LINK.replace("192.168.0.5:47810,10.0.0.2:47810", "exemplo.com/x"), "vortex:opaco",
        }) {
            assertNull(String.valueOf(bad), Computer.Invite.read(bad));
        }
    }

    @Test
    public void aCâmeraLêOQrCode() throws Exception {
        BitMatrix code = new QRCodeWriter().encode(LINK, BarcodeFormat.QR_CODE, 600, 600);
        int width = 1280;
        int height = 720;
        byte[] frame = new byte[width * height * 3 / 2];
        Arrays.fill(frame, (byte) 200);
        // A câmera entrega a imagem deitada.
        for (int y = 0; y < 600; y++) {
            for (int x = 0; x < 600; x++) {
                if (code.get(y, 599 - x)) frame[(y + 60) * width + x + 300] = 30;
            }
        }
        assertEquals(LINK, QrView.decode(frame, width, height));
        assertNull(QrView.decode(new byte[width * height * 3 / 2], width, height));
    }

    @Test
    public void aPrimeiraTelaExplicaComoParear() throws Exception {
        try (var controller = Robolectric.buildActivity(MainActivity.class)) {
            MainActivity activity = controller.setup().get();
            String screen = text(activity.getWindow().getDecorView());
            assertTrue(screen, screen.contains("Ligue ao seu computador"));
            assertTrue(screen, screen.contains("Ler QR code"));
            photo(activity, "android-inicio");
        }
    }

    @Test
    public void umLinkDeOutroAplicativoPedeConfirmação() {
        Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(LINK));
        try (var controller = Robolectric.buildActivity(MainActivity.class, intent)) {
            controller.setup();
            AlertDialog dialog = (AlertDialog) ShadowAlertDialog.getLatestDialog();
            assertEquals("Parear com Meu PC?", shadowOf(dialog).getTitle().toString());
            assertFalse(new Computer(RuntimeEnvironment.getApplication()).isPaired());
        }
    }

    @Test
    public void umTipoDesconhecidoMostraTodosOsArquivos() {
        shadowOf(MimeTypeMap.getSingleton()).addExtensionMimeTypeMapping("mp4", "video/mp4");
        assertArrayEquals(new String[] {"video/mp4"}, MainActivity.types(new String[] {".mp4"}));
        assertArrayEquals(new String[0], MainActivity.types(new String[] {".mp4,.srt"}));
    }

    /** Com o Vortex de verdade aberto: e2e/phone.mjs passa o convite. */
    @Test
    public void pareiaComOComputadorReal() throws Exception {
        String link = System.getenv("VORTEX_CONVITE");
        Assume.assumeTrue("sem computador neste teste", link != null && !link.isEmpty());
        Computer computer = new Computer(RuntimeEnvironment.getApplication());

        String other = link.replaceFirst("d=[0-9a-f]{64}", "d=" + DIGITAL);
        assertThrows("outro computador no lugar", IOException.class, () -> onThread(() -> computer.pair(Computer.Invite.read(other), "x")));
        assertFalse(computer.isPaired());

        onThread(() -> computer.pair(Computer.Invite.read(link), "Android simulado"));
        assertTrue(computer.isPaired());
        AtomicReference<String> base = new AtomicReference<>();
        onThread(() -> {
            base.set(computer.find());
            JSONObject state = computer.state(base.get());
            assertNotNull(state.getJSONArray("andamento"));
            assertNotNull(state.getJSONArray("terminados"));
            assertTrue(state.getInt("trabalhos") >= 0);
        });
        assertTrue(base.get(), base.get().startsWith("https://"));

        // O aplicativo abre direto na interface do computador.
        try (var controller = Robolectric.buildActivity(MainActivity.class)) {
            MainActivity activity = controller.setup().get();
            WebView web = null;
            for (int i = 0; i < 100 && web == null; i++) {
                Thread.sleep(100);
                shadowOf(Looper.getMainLooper()).idle();
                web = find(activity.getWindow().getDecorView());
            }
            assertNotNull("a interface abriu", web);
            assertEquals(base.get() + "/", shadowOf(web).getLastLoadedUrl());
            assertTrue(CookieManager.getInstance().getCookie(base.get()).contains(computer.credential()));
        }
    }

    /** Imagem da tela, para conferir a aparência. */
    private static void photo(MainActivity activity, String name) throws IOException {
        String folder = System.getenv("E2E_SCREENSHOTS");
        if (folder == null || folder.isEmpty()) return;
        View view = activity.getWindow().getDecorView();
        Bitmap image = Bitmap.createBitmap(view.getWidth(), view.getHeight(), Bitmap.Config.ARGB_8888);
        view.draw(new Canvas(image));
        try (FileOutputStream out = new FileOutputStream(folder + "/" + name + ".png")) {
            image.compress(Bitmap.CompressFormat.PNG, 100, out);
        }
    }

    interface Work {
        void run() throws Exception;
    }

    /** A rede não pode ser usada na linha da tela, como no aparelho. */
    private static void onThread(Work work) throws Exception {
        AtomicReference<Throwable> failure = new AtomicReference<>();
        Thread thread = new Thread(() -> {
            try {
                work.run();
            } catch (Throwable e) {
                failure.set(e);
            }
        });
        thread.start();
        thread.join(40_000);
        if (failure.get() instanceof Exception) throw (Exception) failure.get();
        if (failure.get() != null) throw new AssertionError(failure.get());
    }

    private static WebView find(View view) {
        if (view instanceof WebView) return (WebView) view;
        if (view instanceof ViewGroup) {
            for (int i = 0; i < ((ViewGroup) view).getChildCount(); i++) {
                WebView found = find(((ViewGroup) view).getChildAt(i));
                if (found != null) return found;
            }
        }
        return null;
    }

    private static String text(View view) {
        StringBuilder all = new StringBuilder();
        if (view instanceof TextView) all.append(((TextView) view).getText()).append('\n');
        if (view instanceof ViewGroup) {
            for (int i = 0; i < ((ViewGroup) view).getChildCount(); i++) all.append(text(((ViewGroup) view).getChildAt(i)));
        }
        return all.toString();
    }
}
