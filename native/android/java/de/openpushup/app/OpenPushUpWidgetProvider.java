package de.openpushup.app;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.Context;
import android.content.SharedPreferences;
import android.view.View;
import android.widget.RemoteViews;

/** Home screen widget (4x2): shows today's day, target, progress and streak. */
public class OpenPushUpWidgetProvider extends AppWidgetProvider {

    public static final String PREFS = WidgetSupport.PREFS;

    @Override
    public void onUpdate(Context context, AppWidgetManager appWidgetManager, int[] appWidgetIds) {
        updateAll(context);
    }

    public static void updateAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        int[] ids = WidgetSupport.widgetIds(context, OpenPushUpWidgetProvider.class);
        if (ids.length == 0) {
            return;
        }
        SharedPreferences prefs = WidgetSupport.prefs(context);
        for (int id : ids) {
            manager.updateAppWidget(id, build(context, prefs));
        }
    }

    private static RemoteViews build(Context context, SharedPreferences prefs) {
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget_open_push_up);

        int day = prefs.getInt("dayNumber", 0);
        int target = prefs.getInt("target", 0);
        int done = prefs.getInt("done", 0);
        int streak = prefs.getInt("streak", 0);
        String exercise = prefs.getString("exerciseName", "Liegestütze");
        boolean completed = prefs.getBoolean("completed", false);
        boolean ended = prefs.getBoolean("ended", false);
        boolean proofMode = prefs.getBoolean("proofMode", false);
        boolean jokerFree = prefs.getBoolean("jokerFree", false);

        if (ended) {
            views.setTextViewText(R.id.widget_day, "JAHR VOLLBRACHT");
            views.setTextViewText(R.id.widget_status, "Geschafft");
            views.setTextColor(R.id.widget_status, WidgetSupport.COLOR_ACCENT);
            views.setTextViewText(R.id.widget_target, "365");
            views.setTextColor(R.id.widget_target, WidgetSupport.COLOR_ACCENT);
            views.setTextViewText(R.id.widget_progress, "Alle Tage erledigt");
            views.setViewVisibility(R.id.widget_progress_wrap, View.GONE);
            views.setTextViewText(R.id.widget_footer, "Tippen für den Rückblick");
        } else if (day < 1) {
            views.setTextViewText(R.id.widget_day, "OPEN PUSH-UP");
            views.setTextViewText(R.id.widget_status, "Bereit");
            views.setTextColor(R.id.widget_status, WidgetSupport.COLOR_ACCENT);
            views.setTextViewText(R.id.widget_target, "Tag 1");
            views.setTextColor(R.id.widget_target, WidgetSupport.COLOR_TEXT);
            views.setTextViewText(R.id.widget_progress, "Jeden Tag eine Wiederholung mehr.");
            views.setViewVisibility(R.id.widget_progress_wrap, View.GONE);
            views.setTextViewText(R.id.widget_footer, "Tippen zum Starten");
        } else {
            views.setViewVisibility(R.id.widget_progress_wrap, View.VISIBLE);
            views.setTextViewText(R.id.widget_day, "TAG " + day);
            views.setTextViewText(R.id.widget_target, String.valueOf(target));
            views.setTextColor(R.id.widget_target, completed ? WidgetSupport.COLOR_ACCENT : WidgetSupport.COLOR_TEXT);
            views.setTextViewText(R.id.widget_progress, exercise + " · " + done + " / " + target);
            int pct = WidgetSupport.percent(done, target);
            views.setProgressBar(R.id.widget_progress_bar, 100, completed ? 100 : pct, false);

            if (completed) {
                views.setTextViewText(R.id.widget_status, proofMode ? "Erledigt · KI" : "Erledigt");
                views.setTextColor(R.id.widget_status, WidgetSupport.COLOR_ACCENT);
            } else if (done > 0) {
                views.setTextViewText(R.id.widget_status, "Noch " + Math.max(0, target - done));
                views.setTextColor(R.id.widget_status, WidgetSupport.COLOR_AMBER);
            } else {
                views.setTextViewText(R.id.widget_status, "Heute offen");
                views.setTextColor(R.id.widget_status, WidgetSupport.COLOR_MUTED);
            }

            String footer = "Serie " + streak + (jokerFree ? " · Joker frei" : "");
            views.setTextViewText(R.id.widget_footer, footer);
        }

        WidgetSupport.bindTap(context, views, R.id.widget_root);
        return views;
    }
}
