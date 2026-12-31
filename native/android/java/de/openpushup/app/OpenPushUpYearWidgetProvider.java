package de.openpushup.app;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.Context;
import android.content.SharedPreferences;
import android.widget.RemoteViews;
import java.util.Locale;

/** Year widget (3x2): year progress, total reps, streak and season. */
public class OpenPushUpYearWidgetProvider extends AppWidgetProvider {

    @Override
    public void onUpdate(Context context, AppWidgetManager appWidgetManager, int[] appWidgetIds) {
        updateAll(context);
    }

    public static void updateAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        int[] ids = WidgetSupport.widgetIds(context, OpenPushUpYearWidgetProvider.class);
        if (ids.length == 0) {
            return;
        }
        SharedPreferences prefs = WidgetSupport.prefs(context);
        for (int id : ids) {
            manager.updateAppWidget(id, build(context, prefs));
        }
    }

    private static RemoteViews build(Context context, SharedPreferences prefs) {
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget_open_push_up_year);

        int daysDone = prefs.getInt("daysDone", 0);
        int totalReps = prefs.getInt("totalReps", 0);
        int day = prefs.getInt("dayNumber", 0);
        int streak = prefs.getInt("streak", 0);
        boolean ended = prefs.getBoolean("ended", false);
        boolean started = WidgetSupport.isStarted(prefs);
        String season = WidgetSupport.seasonLabel(prefs);

        String title;
        if (!started && daysDone == 0) {
            title = season.isEmpty() ? "OPEN PUSH-UP" : "OPEN PUSH-UP · " + season.toUpperCase(Locale.GERMANY);
        } else {
            title = season.isEmpty() ? "JAHR" : "JAHR · " + season.toUpperCase(Locale.GERMANY);
        }
        views.setTextViewText(R.id.year_title, title);

        int shownDays = ended ? WidgetSupport.YEAR_DAYS : Math.max(0, Math.min(WidgetSupport.YEAR_DAYS, daysDone));
        views.setTextViewText(R.id.year_days_done, String.valueOf(shownDays));
        views.setTextColor(R.id.year_days_done, shownDays > 0 ? WidgetSupport.COLOR_ACCENT : WidgetSupport.COLOR_TEXT);
        views.setTextViewText(R.id.year_day, "TAG " + Math.max(1, Math.min(WidgetSupport.YEAR_DAYS, day)) + " / " + WidgetSupport.YEAR_DAYS);
        views.setProgressBar(
            R.id.year_progress_bar,
            100,
            WidgetSupport.percent(shownDays, WidgetSupport.YEAR_DAYS),
            false
        );

        views.setTextViewText(R.id.year_reps, WidgetSupport.formatNumber(Math.max(0, totalReps)) + " Wiederholungen");
        views.setTextViewText(R.id.year_footer, ended ? "Jahr vollbracht" : "Serie " + Math.max(0, streak));

        WidgetSupport.bindTap(context, views, R.id.year_root);
        return views;
    }
}
