package studio.vortex.celular;

import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.net.Uri;
import android.os.Environment;
import android.provider.MediaStore;
import android.webkit.MimeTypeMap;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.URL;
import java.util.Locale;
import javax.net.ssl.HttpsURLConnection;

/** Guarda na galeria do celular os arquivos que estão no computador. */
final class Files {
    private Files() {}

    static String type(String name) {
        String ending = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ending);
        return type == null ? "application/octet-stream" : type;
    }

    /** Baixa o arquivo e devolve o endereço dele no celular. Bloqueia. */
    static Uri save(Context context, Computer computer, String url, String name) throws IOException {
        String type = type(name);
        Uri place;
        String folder;
        if (type.startsWith("video/")) {
            place = MediaStore.Video.Media.EXTERNAL_CONTENT_URI;
            folder = Environment.DIRECTORY_MOVIES;
        } else if (type.startsWith("image/") && !type.contains("svg")) {
            place = MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
            folder = Environment.DIRECTORY_PICTURES;
        } else if (type.startsWith("audio/")) {
            place = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI;
            folder = Environment.DIRECTORY_MUSIC;
        } else {
            place = MediaStore.Downloads.EXTERNAL_CONTENT_URI;
            folder = Environment.DIRECTORY_DOWNLOADS;
        }
        HttpsURLConnection connection = computer.open(new URL(url));
        if (connection.getResponseCode() != 200) throw new IOException("O arquivo não está mais no computador.");
        long expected = connection.getContentLengthLong();

        ContentResolver resolver = context.getContentResolver();
        ContentValues values = new ContentValues();
        values.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
        values.put(MediaStore.MediaColumns.MIME_TYPE, type);
        values.put(MediaStore.MediaColumns.RELATIVE_PATH, folder + "/Vortex Studio");
        values.put(MediaStore.MediaColumns.IS_PENDING, 1);
        Uri file = resolver.insert(place, values);
        if (file == null) throw new IOException("O celular não abriu espaço para o arquivo.");
        try (InputStream in = connection.getInputStream(); OutputStream out = resolver.openOutputStream(file)) {
            if (out == null) throw new IOException("O celular não abriu espaço para o arquivo.");
            byte[] buffer = new byte[128 * 1024];
            long total = 0;
            for (int n; (n = in.read(buffer)) > 0; total += n) out.write(buffer, 0, n);
            if (expected >= 0 && total != expected) throw new IOException("A conexão caiu antes do fim.");
        } catch (IOException e) {
            // Um pedaço de vídeo não pode aparecer na galeria.
            resolver.delete(file, null, null);
            throw e;
        }
        ContentValues ready = new ContentValues();
        ready.put(MediaStore.MediaColumns.IS_PENDING, 0);
        resolver.update(file, ready, null, null);
        return file;
    }
}
