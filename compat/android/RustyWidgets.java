package org.rowser.compat;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.widget.RemoteViews;
import android.widget.RemoteViewsService;
import org.json.JSONArray;
import org.json.JSONObject;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;

/** Native launcher widgets. Never initializes Rust, WebView or a network client. */
public final class RustyWidgets {
    static final int SEARCH=0, EXPRESS=1, BOOKMARKS=2, COMPACT_BOOKMARKS=3;
    static final String ACTION_SEARCH="org.rowser.compat.widget.SEARCH";
    static final String ACTION_EXPRESS="org.rowser.compat.widget.EXPRESS";
    static final String ACTION_BOOKMARKS="org.rowser.compat.widget.BOOKMARKS";
    static final String ACTION_LINK="org.rowser.compat.widget.LINK";
    private static final String KIND="widget_kind", KEY="widget_key";
    private static final String[] DEFAULT_NAMES={"Google","YouTube","Яндекс","Steam"};
    private static final String[] DEFAULT_URLS={"https://www.google.com/","https://www.youtube.com/","https://ya.ru/","https://store.steampowered.com/"};
    private RustyWidgets(){}
    // Shared defaults for the native start page and the launcher widget.
    static JSONArray defaultShortcuts(){
        JSONArray result=new JSONArray();
        for(int i=0;i<DEFAULT_NAMES.length;i++){
            JSONObject entry=new JSONObject();
            try{entry.put("title",DEFAULT_NAMES[i]);entry.put("url",DEFAULT_URLS[i]);result.put(entry);}
            catch(org.json.JSONException impossible){throw new AssertionError(impossible);}
        }
        return result;
    }
    private static SharedPreferences prefs(Context c){return c.getSharedPreferences("MainActivity",Context.MODE_PRIVATE);}
    static boolean widgetIntent(Intent i){
        if(i==null)return false;
        String action=i.getAction();
        return ACTION_SEARCH.equals(action)||ACTION_EXPRESS.equals(action)||ACTION_BOOKMARKS.equals(action)||ACTION_LINK.equals(action);
    }
    private static String clip(String value,int max){
        if(value==null)return "";
        int n=value.codePointCount(0,value.length());
        return n<=max?value:value.substring(0,value.offsetByCodePoints(0,max));
    }
    private static boolean valid(String url){
        if(url==null||url.length()==0||url.length()>2048)return false;
        try{
            Uri u=Uri.parse(url);String scheme=u.getScheme(),host=u.getHost();
            return ("https".equals(scheme)||"http".equals(scheme))&&host!=null&&!host.isEmpty()&&u.getUserInfo()==null;
        }catch(RuntimeException e){return false;}
    }
    static final class Entry {
        final String title,url,host,key;
        Entry(String title,String url){
            this.url=url;this.host=clip(Uri.parse(url).getHost(),80);
            this.title=clip(title==null||title.trim().isEmpty()?host:title,120);
            this.key=keyFor(url);
        }
    }
    private static String keyFor(String url){
        try{
            byte[] digest=MessageDigest.getInstance("SHA-256").digest(url.getBytes(StandardCharsets.UTF_8));
            // Compact opaque key, so URLs are not copied into every launcher's row intent.
            char[] chars="0123456789abcdef".toCharArray(),out=new char[digest.length*2];
            for(int i=0;i<digest.length;i++){int b=digest[i]&255;out[2*i]=chars[b>>>4];out[2*i+1]=chars[b&15];}
            return new String(out);
        }catch(java.security.NoSuchAlgorithmException e){throw new AssertionError(e);}
    }
    static List<Entry> snapshot(Context c,int kind){
        if(kind!=EXPRESS&&kind!=BOOKMARKS&&kind!=COMPACT_BOOKMARKS)return Collections.emptyList();
        ArrayList<Entry> list=new ArrayList<>();
        String raw=prefs(c).getString(kind==EXPRESS?"express_shortcuts":"bookmarks",kind==EXPRESS?"":"[]");
        if(kind==EXPRESS&&raw.isEmpty()){
            for(int i=0;i<DEFAULT_NAMES.length;i++)list.add(new Entry(DEFAULT_NAMES[i],DEFAULT_URLS[i]));
            return list;
        }
        if(raw.length()>600000)return list;
        try{
            JSONArray a=new JSONArray(raw);int limit=kind==EXPRESS?12:100;
            for(int i=0;i<a.length()&&list.size()<limit;i++){
                JSONObject row=a.optJSONObject(i);if(row==null)continue;
                String url=row.optString("url");
                if(valid(url))list.add(new Entry(row.optString("title"),url));
            }
        }catch(org.json.JSONException ignored){}
        return list;
    }
    static String resolveLink(Context c,Intent intent){
        if(intent==null||!ACTION_LINK.equals(intent.getAction()))return null;
        int kind=intent.getIntExtra(KIND,-1);String key=intent.getStringExtra(KEY);
        if(key==null||key.length()!=64)return null;
        for(Entry item:snapshot(c,kind))if(key.equals(item.key))return item.url;
        return null;
    }
    private static final class Palette {
        final int bg,field,ink,muted,accent,background;
        Palette(Context c){
            int mode=prefs(c).getInt("theme_mode",0);
            boolean dark=mode==2||mode==3||(mode==0&&(c.getResources().getConfiguration().uiMode&Configuration.UI_MODE_NIGHT_MASK)==Configuration.UI_MODE_NIGHT_YES);
            bg=mode==3?0xff000000:dark?0xff15191e:0xfffafbfc;
            field=mode==3?0xff151515:dark?0xff252c35:0xffedf1f5;
            ink=dark?0xffe6edf3:0xff18232f;muted=dark?0xffa4afbd:0xff64748b;
            accent=dark?0xff00b4f0:0xff186b91;
            background=mode==3?R.drawable.widget_amoled:dark?R.drawable.widget_dark:R.drawable.widget_light;
        }
    }
    static PendingIntent launch(Context c,int widgetId,int kind,String action,boolean collection){
        Intent i=new Intent(c,MainActivity.class).setAction(action)
            .setData(Uri.parse("rusty-widget://launch/"+widgetId+"/"+kind+"/"+action))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK|Intent.FLAG_ACTIVITY_CLEAR_TOP|Intent.FLAG_ACTIVITY_SINGLE_TOP)
            .putExtra(KIND,kind);
        int flags=PendingIntent.FLAG_UPDATE_CURRENT;
        if(collection){if(Build.VERSION.SDK_INT>=31)flags|=PendingIntent.FLAG_MUTABLE;}
        else flags|=PendingIntent.FLAG_IMMUTABLE;
        return PendingIntent.getActivity(c,widgetId,i,flags);
    }
    private static RemoteViews row(Context c,Entry item,Palette p,int kind){
        boolean compact=kind==COMPACT_BOOKMARKS;
        RemoteViews v=new RemoteViews(c.getPackageName(),compact?R.layout.widget_compact_item:R.layout.widget_item);
        String mark=item.host.isEmpty()?"?":item.host.substring(0,item.host.offsetByCodePoints(0,1)).toUpperCase(Locale.ROOT);
        v.setTextViewText(R.id.widget_mark,mark);
        v.setTextColor(R.id.widget_mark,p.accent);
        v.setTextViewText(R.id.widget_item_title,item.title);
        v.setTextColor(R.id.widget_item_title,p.ink);
        if(!compact){
            v.setTextViewText(R.id.widget_host,item.host);
            v.setTextColor(R.id.widget_host,p.muted);
            v.setInt(R.id.widget_item_root,"setBackgroundColor",p.field);
        }
        v.setOnClickFillInIntent(R.id.widget_item_root,new Intent().putExtra(KEY,item.key));
        return v;
    }
    static RemoteViews render(Context c,int id,int kind){
        Palette p=new Palette(c);
        if(kind==SEARCH){
            RemoteViews v=new RemoteViews(c.getPackageName(),R.layout.widget_search);
            v.setInt(R.id.widget_search_bar,"setBackgroundResource",p.background);
            v.setTextColor(R.id.widget_title,p.ink);
            v.setTextColor(R.id.widget_action,p.accent);
            v.setOnClickPendingIntent(R.id.widget_search_bar,launch(c,id,kind,ACTION_SEARCH,false));
            v.setOnClickPendingIntent(R.id.widget_action,launch(c,id,kind,ACTION_SEARCH,false));
            return v;
        }
        boolean compact=kind==COMPACT_BOOKMARKS;
        RemoteViews v=new RemoteViews(c.getPackageName(),compact?R.layout.widget_compact_bookmarks:R.layout.widget_collection);
        v.setInt(R.id.widget_root,"setBackgroundResource",p.background);
        if(!compact){
            v.setTextViewText(R.id.widget_title,kind==EXPRESS?"Экспресс-панель":"Закладки");
            v.setTextColor(R.id.widget_title,p.ink);
            v.setTextColor(R.id.widget_action,p.accent);
        }
        v.setTextColor(R.id.widget_empty,p.muted);
        v.setTextViewText(R.id.widget_empty,kind==EXPRESS?"Добавьте ярлыки в Rusty":"Добавьте закладки в Rusty");
        String action=kind==EXPRESS?ACTION_EXPRESS:ACTION_BOOKMARKS;
        PendingIntent open=launch(c,id,kind,action,false);
        if(!compact){v.setOnClickPendingIntent(R.id.widget_header,open);v.setOnClickPendingIntent(R.id.widget_action,open);}
        v.setOnClickPendingIntent(R.id.widget_empty,open);
        v.setPendingIntentTemplate(R.id.widget_grid,launch(c,id,kind,ACTION_LINK,true));
        v.setEmptyView(R.id.widget_grid,R.id.widget_empty);
        if(Build.VERSION.SDK_INT>=31){
            // No bound service on Android 12+: the launcher receives a bounded collection.
            RemoteViews.RemoteCollectionItems.Builder items=new RemoteViews.RemoteCollectionItems.Builder().setViewTypeCount(1);
            long index=0;
            for(Entry item:snapshot(c,kind))items.addItem(index++,row(c,item,p,kind));
            v.setRemoteAdapter(R.id.widget_grid,items.build());
        }else{
            Intent service=new Intent(c,CollectionService.class).putExtra(KIND,kind)
                .setData(Uri.parse("rusty-widget://collection/"+id+"/"+kind));
            v.setRemoteAdapter(R.id.widget_grid,service);
        }
        return v;
    }
    private static void update(Context c,AppWidgetManager manager,int id,int kind){
        try{
            manager.updateAppWidget(id,render(c,id,kind));
            if(kind!=SEARCH&&Build.VERSION.SDK_INT<31)manager.notifyAppWidgetViewDataChanged(id,R.id.widget_grid);
        }catch(RuntimeException e){android.util.Log.w("RustyWidgets","Widget update failed",e);}
    }
    static void refresh(Context c,int kind){
        AppWidgetManager manager=AppWidgetManager.getInstance(c);
        Class<?> provider=kind==SEARCH?Search.class:kind==EXPRESS?Express.class:kind==COMPACT_BOOKMARKS?CompactBookmarks.class:Bookmarks.class;
        int[] ids=manager.getAppWidgetIds(new ComponentName(c,provider));
        for(int id:ids)update(c,manager,id,kind);
    }
    static void refreshAll(Context c){
        refresh(c,SEARCH);refresh(c,EXPRESS);refreshBookmarks(c);
    }
    static void refreshBookmarks(Context c){refresh(c,BOOKMARKS);refresh(c,COMPACT_BOOKMARKS);}
    public abstract static class Provider extends AppWidgetProvider {
        protected abstract int kind();
        @Override public void onUpdate(Context c,AppWidgetManager m,int[] ids){
            for(int id:ids)update(c,m,id,kind());
        }
        @Override public void onAppWidgetOptionsChanged(Context c,AppWidgetManager m,int id,Bundle options){
            update(c,m,id,kind());
        }
        @Override public void onReceive(Context c,Intent i){
            super.onReceive(c,i);
            if(Intent.ACTION_MY_PACKAGE_REPLACED.equals(i.getAction())||Intent.ACTION_CONFIGURATION_CHANGED.equals(i.getAction()))refresh(c,kind());
        }
    }
    public static final class Search extends Provider {protected int kind(){return SEARCH;}}
    public static final class Express extends Provider {protected int kind(){return EXPRESS;}}
    public static final class Bookmarks extends Provider {protected int kind(){return BOOKMARKS;}}
    public static final class CompactBookmarks extends Provider {protected int kind(){return COMPACT_BOOKMARKS;}}
    /** Compatibility only, bound by the launcher on Android 8–11. No started service. */
    public static final class CollectionService extends RemoteViewsService {
        @Override public RemoteViewsFactory onGetViewFactory(Intent intent){
            final Context c=getApplicationContext();final int kind=intent.getIntExtra(KIND,-1);
            return new RemoteViewsFactory(){
                private volatile List<Entry> data=Collections.emptyList();
                private volatile Palette palette=new Palette(c);
                public void onCreate(){}
                public void onDataSetChanged(){palette=new Palette(c);data=snapshot(c,kind);}
                public void onDestroy(){data=Collections.emptyList();}
                public int getCount(){return data.size();}
                public RemoteViews getViewAt(int position){List<Entry> current=data;return position>=0&&position<current.size()?row(c,current.get(position),palette,kind):null;}
                public RemoteViews getLoadingView(){return null;}
                public int getViewTypeCount(){return 1;}
                public long getItemId(int position){return position;}
                public boolean hasStableIds(){return false;}
            };
        }
    }
}
