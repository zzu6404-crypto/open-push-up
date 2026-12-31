package de.openpushup.app;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.widget.RemoteViews;
import java.util.Locale;

/** Shared helpers for all Open Push-Up home screen widgets. */
final class WidgetSupport {

    static final String PREFS = "opu_widget";
    static final int YEAR_DAYS = 365;

    static final int COLOR_TEXT = Color.parseColor("#F5F6F2");
    static final int COLOR_MUTED = Color.parseColor("#B9BEAE");
    static final int COLOR_DIM = Color.parseColor("#8E9488");
    static final int COLOR_ACCENT = Color.parseColor("#C8F560");
    static final int COLOR_AMBER = Color.parseColor("#F5B84A");

    private WidgetSupport() {}

    static SharedPreferences prefs(Context context) {
        return context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    static int[] widgetIds(Context context, Class<?> provider) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        int[] ids = manager.getAppWidgetIds(new ComponentName(context, provider));
        return ids == null ? new int[0] : ids;
    }

    static int percent(int done, int target) {
        if (target <= 0) {
            return 0;
        }
        return Math.max(0, Math.min(100, Math.round(done * 100f / target)));
    }

    /** Formats a number with German thousands separator (54946 -> "54.946"). */
    static String formatNumber(int value) {
        return String.format(Locale.GERMANY, "%,d", value);
    }

    static String seasonLabel(SharedPreferences prefs) {
        String season = prefs.getString("season", "");
        return season == null ? "" : season.trim();
    }

    static boolean isStarted(SharedPreferences prefs) {
        return prefs.getInt("dayNumber", 0) >= 1;
    }

    /** Makes the whole widget open the app. */
    static void bindTap(Context context, RemoteViews views, int rootId) {
        Intent open = new Intent(context, MainActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent pending = PendingIntent.getActivity(
            context,
            rootId,
            open,
            PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );
        views.setOnClickPendingIntent(rootId, pending);
    }

    /** Refreshes every home screen widget of all four providers. */
    static void updateAllWidgets(Context context) {
        OpenPushUpWidgetProvider.updateAll(context);
        OpenPushUpCompactWidgetProvider.updateAll(context);
        OpenPushUpStreakWidgetProvider.updateAll(context);
        OpenPushUpYearWidgetProvider.updateAll(context);
    }
}
