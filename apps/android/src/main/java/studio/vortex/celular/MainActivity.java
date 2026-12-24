package studio.vortex.celular;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.net.http.SslError;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.webkit.CookieManager;
import android.webkit.JavascriptInterface;
import android.webkit.MimeTypeMap;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.SslErrorHandler;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import java.io.IOException;
import java.security.cert.X509Certificate;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Pareia com o computador e mostra o Vortex dele, com todas as funções. */
public final class MainActivity extends Activity {
    private static final int PICK = 1;
    private static final int CAMERA = 2;
    private static final int NOTICES = 3;

    private final ExecutorService work = Executors.newCachedThreadPool();
    private Computer computer;
    private FrameLayout root;
    private WebView web;
    private QrView scanner;
    /** Endereço em uso, como https://192.168.0.5:47810. */
    private volatile String base;
    private ValueCallback<Uri[]> picking;
    private View full;
    private WebChromeClient.CustomViewCallback fullDone;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        computer = new Computer(this);
        root = new FrameLayout(this);
        root.setBackgroundColor(Color.BLACK);
        setContentView(root);
        if (!invited(getIntent())) start();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        invited(intent);
    }

    @Override
    protected void onStart() {
        super.onStart();
        WorkService.visible = true;
    }

    @Override
    protected void onStop() {
        WorkService.visible = false;
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        work.shutdown();
        if (web != null) web.destroy();
        super.onDestroy();
    }

    private void start() {
        if (computer.isPaired()) connect();
        else welcome(null);
    }

    /** Link aberto por outro aplicativo. Pode vir de qualquer página: confirma antes. */
    private boolean invited(Intent intent) {
        if (intent == null || !Intent.ACTION_VIEW.equals(intent.getAction())) return false;
        Computer.Invite invite = Computer.Invite.read(intent.getDataString());
        setIntent(new Intent());
        if (invite == null) return false;
        if (web == null) welcome(null);
        new AlertDialog.Builder(this)
                .setTitle("Parear com " + invite.name + "?")
                .setMessage("Continue só se você acabou de ler este código na tela do seu computador.")
                .setPositiveButton("Parear", (d, w) -> pair(invite))
                .setNegativeButton("Cancelar", (d, w) -> {
                    if (web == null) start();
                })
                .show();
        return true;
    }

    // Telas do próprio aplicativo

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private void show(View view) {
        if (scanner != null) scanner.close();
        scanner = null;
        if (web != null && view != web) {
            web.destroy();
            web = null;
        }
        root.removeAllViews();
        root.addView(view, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }

    private LinearLayout page(String title, String text) {
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setGravity(Gravity.CENTER);
        page.setPadding(dp(28), dp(28), dp(28), dp(28));
        ImageView logo = new ImageView(this);
        logo.setImageResource(R.drawable.simbolo);
        page.addView(logo, new LinearLayout.LayoutParams(dp(84), dp(68)));
        page.addView(label(title, 24, R.color.claro));
        page.addView(label(text, 16, R.color.cinza));
        return page;
    }

    private void showPage(LinearLayout page) {
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(page);
        show(scroll);
    }

    private TextView label(String text, int size, int color) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextSize(size);
        view.setTextColor(getColor(color));
        view.setGravity(Gravity.CENTER);
        view.setPadding(0, dp(16), 0, 0);
        return view;
    }

    private Button button(String text, boolean main, Runnable action) {
        Button button = new Button(this);
        button.setText(text);
        button.setAllCaps(false);
        button.setTextSize(16);
        button.setTextColor(getColor(R.color.claro));
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(getColor(main ? R.color.vermelho : R.color.grafite));
        shape.setCornerRadius(dp(10));
        button.setBackground(shape);
        button.setStateListAnimator(null);
        button.setOnClickListener(v -> action.run());
        LinearLayout.LayoutParams place = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(52));
        place.topMargin = dp(14);
        button.setLayoutParams(place);
        return button;
    }

    private void welcome(String problem) {
        LinearLayout page = page("Ligue ao seu computador",
                "1. No computador, abra o Vortex Studio.\n2. Vá em Configurações, Vortex no celular.\n3. Marque “Permitir o acesso pelo celular” e clique em Parear um celular.\n4. Leia o QR code aqui.");
        if (problem != null) page.addView(label(problem, 15, R.color.vermelho));
        page.addView(button("Ler QR code", true, this::scan));
        page.addView(button("Colar código em texto", false, this::paste));
        // Uma lista se lê melhor alinhada à esquerda.
        ((TextView) page.getChildAt(2)).setGravity(Gravity.START);
        showPage(page);
    }

    private void waiting(String text) {
        LinearLayout page = page("Vortex Studio", text);
        ProgressBar bar = new ProgressBar(this);
        bar.setPadding(0, dp(24), 0, 0);
        page.addView(bar);
        showPage(page);
    }

    private void unreachable() {
        LinearLayout page = page("Computador não encontrado",
                "O Vortex Studio precisa estar aberto em " + computer.name() + ", ligado e na mesma rede deste celular.");
        page.addView(button("Tentar de novo", true, this::connect));
        page.addView(button("Parear outro computador", false, () -> welcome(null)));
        showPage(page);
    }

    private void scan() {
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.CAMERA}, CAMERA);
            return;
        }
        FrameLayout screen = new FrameLayout(this);
        QrView view = new QrView(this, this::read, () -> welcome("A câmera não abriu. Use “Colar código em texto”."));
        screen.addView(view);
        LinearLayout below = new LinearLayout(this);
        below.setOrientation(LinearLayout.VERTICAL);
        below.setPadding(dp(20), dp(4), dp(20), dp(20));
        below.setBackgroundColor(0xcc000000);
        below.addView(label("Aponte para o QR code na tela do computador", 16, R.color.claro));
        below.addView(button("Cancelar", false, this::start));
        screen.addView(below, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM));
        show(screen);
        scanner = view;
    }

    private void read(String text) {
        // O leitor pode entregar o mesmo código duas vezes.
        if (scanner == null) return;
        Computer.Invite invite = Computer.Invite.read(text);
        if (invite != null) pair(invite);
    }

    private void paste() {
        EditText field = new EditText(this);
        field.setHint("vortex://parear…");
        FrameLayout box = new FrameLayout(this);
        box.setPadding(dp(20), dp(8), dp(20), 0);
        box.addView(field);
        new AlertDialog.Builder(this)
                .setTitle("Código do computador")
                .setMessage("No computador, clique em “Copiar código em texto” e envie-o para este celular.")
                .setView(box)
                .setPositiveButton("Parear", (d, w) -> {
                    Computer.Invite invite = Computer.Invite.read(field.getText().toString());
                    if (invite == null) welcome("Este texto não é um código do Vortex.");
                    else pair(invite);
                })
                .setNegativeButton("Cancelar", null)
                .show();
    }

    private void pair(Computer.Invite invite) {
        waiting("Pareando com " + invite.name + "…");
        work.execute(() -> {
            try {
                computer.pair(invite, Build.MANUFACTURER + " " + Build.MODEL);
                ui(() -> {
                    if (Build.VERSION.SDK_INT >= 33) {
                        requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, NOTICES);
                    }
                    connect();
                });
            } catch (IOException e) {
                ui(() -> welcome(e.getMessage()));
            }
        });
    }

    private void connect() {
        waiting("Procurando " + computer.name() + "…");
        work.execute(() -> {
            try {
                String found = computer.find();
                ui(() -> {
                    if (found == null) unreachable();
                    else open(found);
                });
            } catch (Computer.Unpaired e) {
                computer.forget();
                ui(() -> welcome(e.getMessage()));
            } catch (IOException e) {
                ui(this::unreachable);
            }
        });
    }

    private void ui(Runnable action) {
        runOnUiThread(() -> {
            if (!isDestroyed() && !isFinishing()) action.run();
        });
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] names, int[] answers) {
        if (request != CAMERA) return;
        if (answers.length > 0 && answers[0] == PackageManager.PERMISSION_GRANTED) scan();
        else welcome("Sem a câmera, use “Colar código em texto”.");
    }

    // A interface do computador

    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"}) // Só abre páginas do computador pareado.
    private void open(String address) {
        base = address;
        CookieManager cookies = CookieManager.getInstance();
        cookies.setCookie(address, "vortex=" + computer.credential() + "; Path=/; Secure; HttpOnly; SameSite=Strict");
        WebView view = new WebView(this);
        view.setBackgroundColor(Color.BLACK);
        WebSettings settings = view.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setTextZoom(100);
        view.addJavascriptInterface(new Phone(), "VortexAndroid");
        view.setWebViewClient(new Pages());
        view.setWebChromeClient(new Screen());
        show(view);
        web = view;
        view.loadUrl(address + "/");
    }

    private boolean ours(String url) {
        return base != null && url != null && url.startsWith(base + "/");
    }

    private void outside(Uri page) {
        if (!"https".equals(page.getScheme()) && !"http".equals(page.getScheme())) return;
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, page));
        } catch (ActivityNotFoundException e) {
            toast("Nenhum navegador neste celular.");
        }
    }

    private void toast(String text) {
        Toast.makeText(this, text, Toast.LENGTH_LONG).show();
    }

    private final class Pages extends WebViewClient {
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            if (ours(request.getUrl().toString())) return false;
            if (request.isForMainFrame()) outside(request.getUrl());
            return true;
        }

        /** O certificado é do próprio computador: vale o que foi lido no QR code, e só ele. */
        @SuppressLint("WebViewClientOnReceivedSslError")
        @Override
        public void onReceivedSslError(WebView view, SslErrorHandler handler, SslError error) {
            X509Certificate certificate = error.getCertificate().getX509Certificate();
            if (ours(error.getUrl()) && certificate != null && Computer.matches(certificate, computer.fingerprint())) {
                handler.proceed();
            } else {
                handler.cancel();
            }
        }

        @Override
        public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
            if (request.isForMainFrame() && view == web) unreachable();
        }

        @Override
        public void onReceivedHttpError(WebView view, WebResourceRequest request, WebResourceResponse response) {
            if (request.isForMainFrame() && view == web) connect();
        }

        @Override
        public void onPageStarted(WebView view, String url, Bitmap icon) {
            if (!ours(url)) view.stopLoading();
        }

        @Override
        public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
            // O Android fechou a página para liberar memória. O trabalho segue no computador.
            if (view == web) connect();
            return true;
        }
    }

    private final class Screen extends WebChromeClient {
        @Override
        public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> result, FileChooserParams params) {
            if (picking != null) picking.onReceiveValue(null);
            picking = result;
            Intent pick = new Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
            String[] types = types(params.getAcceptTypes());
            if (types.length > 0) pick.putExtra(Intent.EXTRA_MIME_TYPES, types);
            pick.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE);
            try {
                startActivityForResult(pick, PICK);
                return true;
            } catch (ActivityNotFoundException e) {
                picking = null;
                toast("Nenhum aplicativo de arquivos neste celular.");
                return false;
            }
        }

        @Override
        public void onShowCustomView(View view, CustomViewCallback callback) {
            if (full != null) {
                callback.onCustomViewHidden();
                return;
            }
            full = view;
            fullDone = callback;
            root.addView(view, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
            bars(false);
        }

        @Override
        public void onHideCustomView() {
            leaveFull();
        }
    }

    private void leaveFull() {
        if (full == null) return;
        root.removeView(full);
        full = null;
        bars(true);
        fullDone.onCustomViewHidden();
    }

    @SuppressWarnings("deprecation") // Forma única antes do Android 11.
    private void bars(boolean on) {
        int awake = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON;
        getWindow().setFlags(on ? 0 : awake, awake);
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController controller = getWindow().getInsetsController();
            getWindow().setDecorFitsSystemWindows(on);
            if (controller == null) return;
            if (on) controller.show(WindowInsets.Type.systemBars());
            else controller.hide(WindowInsets.Type.systemBars());
        } else {
            getWindow().getDecorView().setSystemUiVisibility(on ? 0
                    : View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
    }

    /** Só filtra fotos, sons e vídeos. Legendas e vozes têm tipos que cada celular informa de um jeito. */
    static String[] types(String[] accepted) {
        List<String> types = new ArrayList<>();
        for (String list : accepted) {
            for (String item : list.split(",")) {
                String ending = item.trim();
                if (ending.isEmpty()) continue;
                String type = ending.startsWith(".")
                        ? MimeTypeMap.getSingleton().getMimeTypeFromExtension(ending.substring(1))
                        : ending;
                if (type == null || !type.matches("(video|image|audio)/.*")) return new String[0];
                if (!types.contains(type)) types.add(type);
            }
        }
        return types.toArray(new String[0]);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request != PICK || picking == null) return;
        Uri[] files = null;
        if (result == RESULT_OK && data != null) {
            ClipData many = data.getClipData();
            if (many != null) {
                files = new Uri[many.getItemCount()];
                for (int i = 0; i < files.length; i++) files[i] = many.getItemAt(i).getUri();
            } else if (data.getData() != null) {
                files = new Uri[] {data.getData()};
            }
        }
        picking.onReceiveValue(files);
        picking = null;
    }

    @Override
    @SuppressWarnings("deprecation") // Continua valendo com o alvo deste aplicativo.
    public void onBackPressed() {
        if (full != null) leaveFull();
        else if (web != null && web.canGoBack()) web.goBack();
        else if (web != null || !computer.isPaired()) moveTaskToBack(true);
        else start();
    }

    /** Funções do celular que a interface chama. */
    final class Phone {
        @JavascriptInterface
        public void salvar(String url, String name) {
            fetch(url, name, file -> toast("Salvo no celular: " + name));
        }

        @JavascriptInterface
        public void compartilhar(String url, String name) {
            fetch(url, name, file -> {
                Intent send = new Intent(Intent.ACTION_SEND)
                        .setType(Files.type(name))
                        .putExtra(Intent.EXTRA_STREAM, file)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                send.setClipData(ClipData.newRawUri(name, file));
                startActivity(Intent.createChooser(send, "Compartilhar"));
            });
        }

        @JavascriptInterface
        public void abrir(String url) {
            ui(() -> outside(Uri.parse(url)));
        }

        @JavascriptInterface
        public void trabalhando(boolean on) {
            ui(() -> {
                if (on && WorkService.visible) WorkService.start(MainActivity.this);
            });
        }

        private void fetch(String url, String name, java.util.function.Consumer<Uri> done) {
            if (!ours(url) || !url.startsWith(base + "/midia/")) return;
            ui(() -> toast("Baixando do computador…"));
            work.execute(() -> {
                try {
                    Uri file = Files.save(MainActivity.this, computer, url, name);
                    ui(() -> done.accept(file));
                } catch (IOException e) {
                    ui(() -> toast("Não foi salvo. " + e.getMessage()));
                }
            });
        }
    }
}
