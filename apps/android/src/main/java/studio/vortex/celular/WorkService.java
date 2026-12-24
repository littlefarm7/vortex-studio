package studio.vortex.celular;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.IBinder;
import java.io.IOException;
import java.util.HashSet;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Acompanha o trabalho do computador com o aplicativo fechado e avisa quando um pedido termina
 * ou espera autorização. Encerra sozinho quando não há mais nada em andamento.
 */
public final class WorkService extends Service {
    private static final String WORKING = "andamento";
    private static final String READY = "avisos";
    private static final int ONGOING = 1;
    private static final int ASKING = 2;
    private static final long EVERY = 4000;
    /** Falhas seguidas antes de desistir: cerca de dez minutos sem o computador. */
    private static final int PATIENCE = 40;

    /** A tela já mostra o que está acontecendo: o aviso seria repetido. */
    static volatile boolean visible;

    private static volatile boolean running;
    private Thread watcher;

    static void start(Context context) {
        if (!running) context.startForegroundService(new Intent(context, WorkService.class));
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        NotificationManager notices = getSystemService(NotificationManager.class);
        notices.createNotificationChannel(new NotificationChannel(WORKING, "Trabalho em andamento", NotificationManager.IMPORTANCE_LOW));
        notices.createNotificationChannel(new NotificationChannel(READY, "Vídeos prontos e autorizações", NotificationManager.IMPORTANCE_HIGH));
        startForeground(ONGOING, ongoing("Trabalhando no computador"), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        if (watcher == null) {
            running = true;
            watcher = new Thread(this::watch, "vortex-avisos");
            watcher.start();
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        running = false;
        if (watcher != null) watcher.interrupt();
        super.onDestroy();
    }

    private Notification.Builder notice(String channel, String title, String text) {
        Intent open = new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return new Notification.Builder(this, channel)
                .setSmallIcon(R.drawable.aviso)
                .setColor(getColor(R.color.vermelho))
                .setContentTitle(title)
                .setContentText(text)
                .setStyle(new Notification.BigTextStyle().bigText(text))
                .setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
    }

    private Notification ongoing(String text) {
        return notice(WORKING, "Vortex Studio", text).setOngoing(true).setOnlyAlertOnce(true).build();
    }

    private void watch() {
        Computer computer = new Computer(this);
        NotificationManager notices = getSystemService(NotificationManager.class);
        Set<String> known = null;
        String base = null;
        String shown = "";
        boolean asking = false;
        int idle = 0;
        int failures = 0;
        try {
            while (idle < 3 && failures < PATIENCE) {
                try {
                    if (base == null) base = computer.find();
                    if (base == null) throw new IOException("fora da rede");
                    JSONObject state = computer.state(base);
                    failures = 0;
                    JSONArray working = state.getJSONArray("andamento");
                    JSONArray finished = state.getJSONArray("terminados");
                    // O que terminou antes já foi visto.
                    boolean first = known == null;
                    if (first) known = new HashSet<>();
                    for (int i = 0; i < finished.length(); i++) {
                        JSONObject item = finished.getJSONObject(i);
                        if (known.add(item.getString("id")) && !first && !visible) {
                            String title = item.getBoolean("ok") ? "Pronto: " : "Não terminou: ";
                            notices.notify(item.getString("id"), 0, notice(READY, title + item.getString("canal"), item.getString("titulo")).setAutoCancel(true).build());
                        }
                    }
                    JSONObject waiting = null;
                    for (int i = 0; i < working.length(); i++) {
                        if (working.getJSONObject(i).getBoolean("espera")) waiting = working.getJSONObject(i);
                    }
                    if (waiting != null && !asking && !visible) {
                        notices.notify(ASKING, notice(READY, "Precisa da sua autorização", waiting.getString("canal") + ": " + waiting.getString("titulo")).setAutoCancel(true).build());
                    }
                    if (waiting == null || visible) notices.cancel(ASKING);
                    asking = waiting != null && (asking || !visible);
                    idle = working.length() == 0 && state.getInt("trabalhos") == 0 ? idle + 1 : 0;
                    String now = working.length() > 0 ? working.getJSONObject(0).getString("titulo") : "Trabalhando no computador";
                    if (!now.equals(shown)) {
                        shown = now;
                        notices.notify(ONGOING, ongoing(now));
                    }
                } catch (Computer.Unpaired e) {
                    break;
                } catch (IOException | org.json.JSONException e) {
                    failures++;
                    base = null;
                }
                Thread.sleep(failures > 3 ? EVERY * 3 : EVERY);
            }
        } catch (InterruptedException ignored) {
            // O serviço foi encerrado.
        }
        notices.cancel(ASKING);
        running = false;
        stopForeground(STOP_FOREGROUND_REMOVE);
        stopSelf();
    }
}
