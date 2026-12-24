package studio.vortex.celular;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.SurfaceTexture;
import android.hardware.Camera;
import android.view.Surface;
import android.view.TextureView;
import android.view.WindowManager;
import com.google.zxing.BarcodeFormat;
import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.MultiFormatReader;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.HybridBinarizer;
import java.io.IOException;
import java.util.Arrays;
import java.util.EnumMap;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

/** Câmera que procura um QR code. A imagem é lida no aparelho e descartada. */
@SuppressWarnings("deprecation") // A câmera antiga basta para ler um código e não pede bibliotecas.
@SuppressLint("ViewConstructor")
final class QrView extends TextureView implements TextureView.SurfaceTextureListener {
    private final Consumer<String> onText;
    private final Runnable onFail;
    private final ExecutorService reader = Executors.newSingleThreadExecutor();
    private Camera camera;
    private volatile boolean reading;
    private int width;
    private int height;

    QrView(Context context, Consumer<String> onText, Runnable onFail) {
        super(context);
        this.onText = onText;
        this.onFail = onFail;
        setSurfaceTextureListener(this);
    }

    /** Texto do QR code em um quadro da câmera, ou nulo. */
    static String decode(byte[] luminance, int width, int height) {
        Map<DecodeHintType, Object> hints = new EnumMap<>(DecodeHintType.class);
        hints.put(DecodeHintType.POSSIBLE_FORMATS, Arrays.asList(BarcodeFormat.QR_CODE));
        hints.put(DecodeHintType.TRY_HARDER, true);
        PlanarYUVLuminanceSource source =
                new PlanarYUVLuminanceSource(luminance, width, height, 0, 0, width, height, false);
        try {
            return new MultiFormatReader().decode(new BinaryBitmap(new HybridBinarizer(source)), hints).getText();
        } catch (ReaderException e) {
            return null;
        }
    }

    @Override
    public void onSurfaceTextureAvailable(SurfaceTexture surface, int w, int h) {
        try {
            camera = Camera.open();
            if (camera == null) throw new IOException("sem câmera traseira");
            Camera.Parameters options = camera.getParameters();
            Camera.Size best = null;
            for (Camera.Size size : options.getSupportedPreviewSizes()) {
                // Um código cheio de endereços pede detalhe, mas não a maior imagem.
                if (size.width <= 1920 && (best == null || size.width * size.height > best.width * best.height)) best = size;
            }
            if (best != null) options.setPreviewSize(best.width, best.height);
            if (options.getSupportedFocusModes().contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) {
                options.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
            }
            camera.setParameters(options);
            Camera.Size size = camera.getParameters().getPreviewSize();
            width = size.width;
            height = size.height;
            camera.setPreviewTexture(surface);
            turn(w, h);
            camera.setPreviewCallback((frame, c) -> {
                if (reading) return;
                reading = true;
                byte[] copy = frame.clone();
                reader.execute(() -> {
                    String text = decode(copy, width, height);
                    reading = false;
                    if (text != null) post(() -> onText.accept(text));
                });
            });
            camera.startPreview();
        } catch (IOException | RuntimeException e) {
            close();
            post(onFail);
        }
    }

    /** Deixa a imagem em pé e preenchendo a área, sem esticar. */
    private void turn(int w, int h) {
        Camera.CameraInfo info = new Camera.CameraInfo();
        Camera.getCameraInfo(0, info);
        int screen = getContext().getSystemService(WindowManager.class).getDefaultDisplay().getRotation();
        int degrees = screen == Surface.ROTATION_90 ? 90 : screen == Surface.ROTATION_180 ? 180 : screen == Surface.ROTATION_270 ? 270 : 0;
        int turn = (info.orientation - degrees + 360) % 360;
        camera.setDisplayOrientation(turn);
        float imageWidth = turn % 180 == 0 ? width : height;
        float imageHeight = turn % 180 == 0 ? height : width;
        float scale = Math.max(w / imageWidth, h / imageHeight);
        setScaleX(imageWidth * scale / w);
        setScaleY(imageHeight * scale / h);
    }

    @Override
    public void onSurfaceTextureSizeChanged(SurfaceTexture surface, int w, int h) {
        if (camera != null) turn(w, h);
    }

    @Override
    public boolean onSurfaceTextureDestroyed(SurfaceTexture surface) {
        close();
        return true;
    }

    @Override
    public void onSurfaceTextureUpdated(SurfaceTexture surface) {}

    void close() {
        if (camera != null) {
            camera.setPreviewCallback(null);
            camera.stopPreview();
            camera.release();
            camera = null;
        }
        reader.shutdown();
    }
}
