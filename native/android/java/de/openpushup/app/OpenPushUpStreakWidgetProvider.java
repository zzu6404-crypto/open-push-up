package de.openpushup.app;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.Context;
import android.content.SharedPreferences;
import android.widget.RemoteViews;

/** Streak widget (2x2): current streak, longest streak and joker days this month. */
public class OpenPushUpStreakWidgetProvider extends AppWidgetProvider {

    @Override
    public void onUpdate(Context context, AppWidgetManager appWidgetManager, int[] appWidgetIds) {
        updateAll(context);
    }

    public static void updateAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        int[] ids = WidgetSupport.widgetIds(context, OpenPushUpStreakWidgetProvider.class);
        if (ids.length == 0) {
            return;
        }
        SharedPreferences prefs = WidgetSupport.prefs(context);
        for (int id : ids) {
            manager.updateAppWidget(id, build(context, prefs));
        }
    }

    private static RemoteViews build(Context context, SharedPreferences prefs) {
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget_open_push_up_streak);

        int streak = prefs.getInt("streak", 0);
        int longest = prefs.getInt("longestStreak", 0);
        int daysJoker = prefs.getInt("daysJoker", 0);
        boolean jokerFree = prefs.getBoolean("jokerFree", false);
        boolean ended = prefs.getBoolean("ended", false);
        boolean started = WidgetSupport.isStarted(prefs);

        if (ended) {
            views.setTextViewText(R.id.streak_value, String.valueOf(WidgetSupport.YEAR_DAYS));
            views.setTextViewText(R.id.streak_state, "JAHR VOLLBRACHT");
            views.setTextColor(R.id.streak_state, WidgetSupport.COLOR_ACCENT);
        } else {
            views.setTextViewText(R.id.streak_value, String.valueOf(Math.max(0, streak)));
            if (jokerFree) {
                views.setTextViewText(R.id.streak_state, "JOKER FREI");
                views.setTextColor(R.id.streak_state, WidgetSupport.COLOR_AMBER);
            } else if (streak > 0) {
                views.setTextViewText(R.id.streak_state, "AKTIV");
                views.setTextColor(R.id.streak_state, WidgetSupport.COLOR_ACCENT);
            } else if (started) {
                views.setTextViewText(R.id.streak_state, "HEUTE OFFEN");
                views.setTextColor(R.id.streak_state, WidgetSupport.COLOR_DIM);
            } else {
                views.setTextViewText(R.id.streak_state, "STARTBEREIT");
                views.setTextColor(R.id.streak_state, WidgetSupport.COLOR_DIM);
            }
        }

        int best = Math.max(longest, ended ? streak : 0);
        views.setTextViewText(R.id.streak_longest, "Längste Serie: " + best);
        views.setTextViewText(R.id.streak_joker, "Joker-Tage: " + Math.max(0, daysJoker));

        WidgetSupport.bindTap(context, views, R.id.streak_root);
        return views;
    }
}
