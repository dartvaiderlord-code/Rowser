package org.rowser.compat;
import android.app.*;
import android.animation.ValueAnimator;
import android.animation.Animator;
import android.animation.AnimatorListenerAdapter;
import android.view.animation.DecelerateInterpolator;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.os.Environment;
import android.os.Build;
import android.content.Intent;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.text.TextWatcher;
import android.text.Editable;
import android.graphics.Color;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.content.res.ColorStateList;
import android.text.TextUtils;
import android.net.Uri;
import android.content.Context;
import android.view.*;
import android.view.inputmethod.*;
import android.widget.*;
import android.webkit.*;
import android.net.http.SslError;
import org.json.*;
import java.util.*;

public final class MainActivity extends Activity {
    static { System.loadLibrary("rowser_core"); }
    private static native String nativeCommand(String command,int id,String value);
    private static native boolean nativeAllowed(String value);
    private static native int nativeNavigationPolicy(String current,String target);
    private static native String nativeCacheOrigin(String url);
    private static native int nativeCachePolicy(int site,boolean quick,boolean recent,boolean saver,boolean explicit);
    private static native boolean nativeRecent(int operation,String url);
    private static native int nativeAdClassify(String host,String path,boolean strict);
    private static native int nativeHistorySlots(int mode,int budget,boolean enabled,boolean foreground);
    private static native int nativeMemoryBudget(int mode,int memoryClass,boolean lowRam,int available,int threshold,int pss,int total,boolean low);
    private static native boolean nativeUpdateTab(int id,int kind,String value);
    private final Map<Integer,WebView> views=new LinkedHashMap<>();
    private final ScrollMemory scrollMemory=new ScrollMemory();
    private final Map<Integer,String> lastUrls=new HashMap<>(),lastTitles=new HashMap<>();
    private boolean webOnly=true;
    private int active=0;
    private int PAPER=0xfffafbfc, INK=0xff18232f, MUTED=0xff64748b, FIELD=0xffedf1f5, ACCENT=0xff186b91, SELECTED=0xffe6f0f7;
    private static final String[] THEME_NAMES={"Системная","Светлая","Тёмная","AMOLED"};
    private static final String[] WEB_THEME_NAMES={"Светлое оформление","Как браузер","Как браузер + затемнение","Всегда тёмное (если поддерживается)"};
    private int themeMode=0,webThemeMode=1;
    private boolean darkUi;
    private android.view.ContextThemeWrapper controlsTheme,webThemeContext;
    private LinearLayout addressField;
    private boolean bottomAddress=false,compactTabsEnabled=false;
    private boolean nativeHistoryEnabled=true,preconnectEnabled=false;
    private NativeTurbo nativeTurbo;
    private int nativeHistoryReserved=0;
    private long lastPreconnect=-30000;
    private LinearLayout compactStrip,compactItems;
    private HorizontalScrollView compactScroller;
    private JSONArray compactTabs=new JSONArray();
    private final Map<Integer,android.graphics.Bitmap> compactIcons=new LinkedHashMap<>(16,0.75f,true);
    private AlertDialog settingsRoot,settingsCategory;
    private EditText settingsSearch;
    private int settingsCategoryIndex=-1;
    private boolean compactRenderPending=false;
    private final Runnable compactRenderTask=()->{compactRenderPending=false;renderCompactTabs(false);};
    private LinearLayout toolbar;
    private ChromeButton home,go,tabCount,overflow;
    private String addressUrl="";
    private boolean changingFocus=false;
    private int shownCount=0,tabLimit=6;
    private static final int COMPACT_HEIGHT_DP=46;
    private FrameLayout content;
    private EditText address;
    private ProgressBar progress;
    private boolean destroyed=false;
    private LinearLayout findPanel;
    private EditText findInput;
    private TextView findStatus;
    private WebView findTarget;
    private final Handler uiHandler=new Handler(Looper.getMainLooper());
    private Runnable pendingFind;
    private final java.util.concurrent.ExecutorService imageWorker=java.util.concurrent.Executors.newSingleThreadExecutor();
    private boolean imageBusy=false;
    private FrameLayout root;
    private LinearLayout chromeLayer;
    private ValueAnimator chromeAnimation;
    private float chromeFraction=1f;
    private boolean swipeReveal=false,chromeHidden=false,trackingGesture=false;
    private float touchX,touchY;
    private View touchView;
    private long touchStarted;
    private View videoView;
    private WebChromeClient.CustomViewCallback videoCallback;
    private WebView videoOwner;
    private JSONArray bookmarks=new JSONArray(),historyEntries=new JSONArray();
    private boolean savePending=false,sessionDirty=false,historyDirty=false,bookmarksDirty=false;
    private boolean memorySaver=false,batterySaver=false,lightLoading=false,speedMode=false;
    private int liveBudget=3,memoryClass=128,availableMiB=-1,thresholdMiB=0,totalMiB=0,appPssMiB=0;
    private boolean lowRamDevice=false,systemLowMemory=false,memorySampleRunning=false,memorySampleScheduled=false;
    private int recoverySamples=0;
    private long pressureUntil=0;
    private int pressureCap=Integer.MAX_VALUE;
    private ActivityManager memoryManager;
    private final LinkedHashSet<Integer> tabRecency=new LinkedHashSet<>();
    // No thread is started until a page is opened or diagnostics are requested.
    private final java.util.concurrent.ExecutorService memoryWorker=java.util.concurrent.Executors.newSingleThreadExecutor();
    private final Runnable memoryTick=this::runMemoryTick;
    // WebViews must be owned by Android's UI thread; Rust determines the RAM budget.
    private static final class LivePage {
        final int tab; final String url; WebView view;
        LivePage(int tab,String url,WebView view){this.tab=tab;this.url=url;this.view=view;}
    }
    private static final class LiveHistory {
        final ArrayDeque<LivePage> back=new ArrayDeque<>(),forward=new ArrayDeque<>();
    }
    private final Map<Integer,LiveHistory> liveHistory=new HashMap<>();
    private final LinkedHashSet<LivePage> parked=new LinkedHashSet<>();
    private final Map<WebView,String> knownGet=new IdentityHashMap<>();
    private static final String DEFAULT_HOME="https://www.google.com/";
    private static final String[] SEARCH_NAMES={"Google","Яндекс","DuckDuckGo","Bing"};
    private String homeUrl=DEFAULT_HOME;
    private int searchEngine=0;
    private boolean reuseTabs=true;
    private int startupMode=0;
    private static final String EXPRESS="rowser://start";
    private ScrollView expressView;
    private EditText expressSearch;
    private JSONArray shortcuts;
    private final Set<String> quickSites=new LinkedHashSet<>();
    private final Map<String,Integer> siteCacheModes=new LinkedHashMap<>();
    private static final int SITE_CACHE_LIMIT=24;
    private static final String[] SITE_CACHE_NAMES={"Автоматически","Всегда по правилам HTTP","Приоритет недавнего кэша"};
    private final Map<WebView,String> cacheKeys=new IdentityHashMap<>();
    private final Map<WebView,String> pendingGet=new IdentityHashMap<>();
    private final Set<WebView> recentCacheViews=Collections.newSetFromMap(new IdentityHashMap<WebView,Boolean>());
    private final Set<WebView> loadingInBackground=Collections.newSetFromMap(new IdentityHashMap<WebView,Boolean>());
    private boolean webEngineInitialized=false;
    private final Set<Integer> fromExpress=new HashSet<>();
    private volatile int adMode=1;
    private volatile Set<String> adExceptions=Collections.emptySet();
    private boolean cosmeticAds=false;
    private static final int AD_EXCEPTION_LIMIT=64;
    private final java.util.concurrent.atomic.AtomicLong blockedAds=new java.util.concurrent.atomic.AtomicLong(),blockedTrackers=new java.util.concurrent.atomic.AtomicLong();
    private static boolean timersSuspended=false;
    private boolean activityStopped=false,bookmarksLoaded=false,historyLoaded=false;
    private static final java.util.concurrent.atomic.AtomicBoolean cookieFlushQueued=new java.util.concurrent.atomic.AtomicBoolean();
    private static final java.util.concurrent.ThreadPoolExecutor cookieWorker=
        new java.util.concurrent.ThreadPoolExecutor(0,1,15,java.util.concurrent.TimeUnit.SECONDS,new java.util.concurrent.LinkedBlockingQueue<Runnable>(1));
    private final Runnable saveTask=()->{savePending=false;saveLocal();};
    private static final int BOOKMARK_LIMIT=100,HISTORY_LIMIT=120;
    private JSONObject command(String name,int id,String value){
        try {
            String result=nativeCommand(name,id,value==null?"":value);
            if(result==null)throw new IllegalStateException("Rust controller unavailable");
            JSONObject obj=new JSONObject(result);
            if(!obj.isNull("error"))Toast.makeText(this,obj.optString("error"),Toast.LENGTH_SHORT).show();
            return obj;
        }catch(Exception e){throw new IllegalStateException("Rust controller error",e);}
    }
    private Context uiContext(){return controlsTheme==null?this:controlsTheme;}
    private Context webContext(){
        if(webThemeContext==null)webThemeContext=new android.view.ContextThemeWrapper(this,webThemeResource());
        return webThemeContext;
    }
    private int themeResource(boolean dark){return dark?android.R.style.Theme_Material_NoActionBar:android.R.style.Theme_Material_Light_NoActionBar;}
    private boolean webDark(){return webThemeMode==3||(webThemeMode!=0&&darkUi);}
    private int webThemeResource(){return themeResource(webDark());}
    private AlertDialog.Builder dialogBuilder(){return new AlertDialog.Builder(uiContext());}
    private void readPalette(){
        boolean systemDark=(getResources().getConfiguration().uiMode&android.content.res.Configuration.UI_MODE_NIGHT_MASK)==android.content.res.Configuration.UI_MODE_NIGHT_YES;
        darkUi=themeMode==2||themeMode==3||(themeMode==0&&systemDark);
        PAPER=themeMode==3?0xff000000:darkUi?0xff15191e:0xfffafbfc;
        INK=darkUi?0xffe6edf3:0xff18232f;MUTED=darkUi?0xffa4afbd:0xff64748b;
        FIELD=themeMode==3?0xff151515:darkUi?0xff252c35:0xffedf1f5;
        ACCENT=darkUi?0xff00b4f0:0xff186b91;SELECTED=darkUi?0xff193b4a:0xffe6f0f7;
        controlsTheme=new android.view.ContextThemeWrapper(this,themeResource(darkUi));
        if(webThemeContext!=null)webThemeContext.getTheme().setTo(new android.view.ContextThemeWrapper(this,webThemeResource()).getTheme());
    }
    private void updateSystemBars(){
        getWindow().setStatusBarColor(PAPER);getWindow().setNavigationBarColor(PAPER);
        if(videoView==null)getWindow().getDecorView().setSystemUiVisibility(darkUi?0:View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
    }
    private void applyWebAppearance(WebView page){
        // Framework support begins at API 33. No CSS injection, reload or renderer recreation.
        if(Build.VERSION.SDK_INT>=33){
            // Some OEM WebView providers may not implement the framework API yet.
            try{page.getSettings().setAlgorithmicDarkeningAllowed(webDark()&&webThemeMode>=2);}catch(UnsupportedOperationException ignored){}
        }
        if(Build.VERSION.SDK_INT>=29)page.setForceDarkAllowed(false);
    }
    private void applyTheme(int mode){
        themeMode=Math.max(0,Math.min(3,mode));
        getPreferences(MODE_PRIVATE).edit().putInt("theme_mode",themeMode).apply();
        readPalette();updateSystemBars();
        if(root==null)return;
        root.setBackgroundColor(PAPER);chromeLayer.setBackgroundColor(PAPER);
        addressField.setBackground(shape(FIELD,24));address.setTextColor(INK);address.setHintTextColor(MUTED);
        progress.setProgressTintList(ColorStateList.valueOf(ACCENT));progress.setProgressBackgroundTintList(ColorStateList.valueOf(FIELD));
        for(ChromeButton button:new ChromeButton[]{home,go,tabCount,overflow}){button.setBackground(ripple(Color.TRANSPARENT,24));button.invalidate();}
        if(findPanel!=null){
            findInput.setTextColor(INK);findInput.setHintTextColor(MUTED);findInput.setBackground(shape(FIELD,14));findStatus.setTextColor(MUTED);
            for(int i=0;i<findPanel.getChildCount();i++)if(findPanel.getChildAt(i) instanceof ChromeButton)findPanel.getChildAt(i).invalidate();
        }
        if(expressView!=null){
            int y=expressView.getScrollY();String query=expressSearch==null?"":expressSearch.getText().toString();
            removeExpress();showExpress();
            if(expressSearch!=null)expressSearch.setText(query);
            ScrollView panel=expressView;panel.post(()->{if(expressView==panel)panel.scrollTo(0,y);});
        }
        for(WebView page:views.values())applyWebAppearance(page);
        for(LivePage page:parked)if(page.view!=null)applyWebAppearance(page.view);
        renderCompactTabs();
        refreshSettingsTheme();
        RustyWidgets.refreshAll(this);
    }
    private void themeSettings(){
        dialogBuilder().setTitle("Тема оформления").setSingleChoiceItems(THEME_NAMES,themeMode,(d,i)->{d.dismiss();applyTheme(i);}).setNegativeButton("Отмена",null).show();
    }
    private void setWebThemeMode(int choice){
        webThemeMode=Math.max(0,Math.min(3,choice));
        getPreferences(MODE_PRIVATE).edit().putInt("web_theme_mode",webThemeMode).apply();
        if(webThemeContext!=null)webThemeContext.getTheme().setTo(new android.view.ContextThemeWrapper(this,webThemeResource()).getTheme());
        for(WebView page:views.values())applyWebAppearance(page);
        for(LivePage page:parked)if(page.view!=null)applyWebAppearance(page.view);
    }
    private void webThemeSettings(){
        String note=Build.VERSION.SDK_INT>=33?"На Android 13 и новее WebView может затемнять сайты без собственной тёмной темы.":"На Android 8–12 принудительное затемнение в этой сборке недоступно.";
        dialogBuilder().setTitle("Оформление сайтов").setSingleChoiceItems(WEB_THEME_NAMES,webThemeMode,(d,i)->{
            setWebThemeMode(i);
            Toast.makeText(this,"Некоторые сайты изменят оформление при следующей загрузке.",Toast.LENGTH_SHORT).show();
        }).setPositiveButton("Готово",null).setNeutralButton("Справка",(d,i)->dialogBuilder().setTitle("Оформление сайтов").setMessage(note+" Сайты могут запрещать затемнение или использовать собственную тему. Rusty не перезагружает страницы при переключении.").setPositiveButton("OK",null).show()).show();
    }
    @Override public void onConfigurationChanged(android.content.res.Configuration configuration){
        super.onConfigurationChanged(configuration);
        boolean night=(configuration.uiMode&android.content.res.Configuration.UI_MODE_NIGHT_MASK)==android.content.res.Configuration.UI_MODE_NIGHT_YES;
        if(themeMode==0&&root!=null&&night!=darkUi)applyTheme(0);
    }
    private int dp(int value){return Math.round(value*getResources().getDisplayMetrics().density);}
    private GradientDrawable shape(int color,int radius){
        GradientDrawable d=new GradientDrawable();d.setColor(color);d.setCornerRadius(dp(radius));return d;
    }
    private RippleDrawable ripple(int fill,int radius){
        return new RippleDrawable(ColorStateList.valueOf(darkUi?0x3300b4f0:0x24186b91),shape(fill,radius),shape(Color.WHITE,radius));
    }
    // Draw only the tiny native toolbar glyphs; no icon fonts, images or new libraries.
    private final class ChromeButton extends Button{
        private final Paint pen=new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Path path=new Path();
        private String glyph;
        private int count=1;
        ChromeButton(String glyph,String label,Runnable action){
            super(MainActivity.this.uiContext());this.glyph=glyph;
            setContentDescription(label);setTooltipText(label);setMinWidth(0);setMinimumWidth(0);
            setMinHeight(0);setMinimumHeight(0);setPadding(0,0,0,0);
            setBackground(ripple(Color.TRANSPARENT,24));setStateListAnimator(null);
            setOnClickListener(v->action.run());
        }
        void setGlyph(String value,String label){
            if(!glyph.equals(value)){glyph=value;invalidate();}
            setContentDescription(label);setTooltipText(label);
        }
        void setCount(int value){
            if(count!=value){count=value;invalidate();}
            setContentDescription("Вкладки: "+value);setTooltipText("Вкладки: "+value);
        }
        @Override protected void onDraw(Canvas c){
            c.save();float unit=dp(24)/24f;
            c.translate((getWidth()-24*unit)/2f,(getHeight()-24*unit)/2f);c.scale(unit,unit);
            pen.setColor(isEnabled()?INK:MUTED);pen.setStyle(Paint.Style.STROKE);
            pen.setStrokeWidth(1.8f);pen.setStrokeCap(Paint.Cap.ROUND);pen.setStrokeJoin(Paint.Join.ROUND);
            path.reset();
            switch(glyph){
                case "home":path.moveTo(3,11);path.lineTo(12,3.5f);path.lineTo(21,11);path.moveTo(5.5f,9);path.lineTo(5.5f,20);path.lineTo(10,20);path.lineTo(10,14);path.lineTo(14,14);path.lineTo(14,20);path.lineTo(18.5f,20);path.lineTo(18.5f,9);c.drawPath(path,pen);break;
                case "go":c.drawLine(4,12,19,12,pen);path.moveTo(13,6);path.lineTo(19,12);path.lineTo(13,18);c.drawPath(path,pen);break;
                case "reload":c.drawArc(4,4,20,20,40,295,false,pen);path.moveTo(19,3.8f);path.lineTo(19.6f,10);path.lineTo(13.5f,9.7f);c.drawPath(path,pen);break;
                case "tabs":c.drawRoundRect(4,4,20,20,4,4,pen);pen.setStyle(Paint.Style.FILL);pen.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));pen.setTextSize(11);pen.setTextAlign(Paint.Align.CENTER);c.drawText(Integer.toString(count),12,16,pen);break;
                case "more":pen.setStyle(Paint.Style.FILL);for(int y=6;y<=18;y+=6)c.drawCircle(12,y,1.5f,pen);break;
                case "plus":c.drawLine(4,12,20,12,pen);c.drawLine(12,4,12,20,pen);break;
                case "close":c.drawLine(7,7,17,17,pen);c.drawLine(17,7,7,17,pen);break;
                case "up":path.moveTo(6,15);path.lineTo(12,9);path.lineTo(18,15);c.drawPath(path,pen);break;
                case "down":path.moveTo(6,9);path.lineTo(12,15);path.lineTo(18,9);c.drawPath(path,pen);break;
            }
            c.restore();
        }
    }
    private ChromeButton icon(String glyph,String label,Runnable action){return new ChromeButton(glyph,label,action);}
    private TextView label(String value,int sp,int color){
        TextView t=new TextView(uiContext());t.setText(value);t.setTextSize(sp);t.setTextColor(color);return t;
    }
    private void updateAddress(){
        String display=EXPRESS.equals(addressUrl)?"":addressUrl;
        if(!address.hasFocus()&&!addressUrl.isEmpty()&&!EXPRESS.equals(addressUrl)){
            Uri u=Uri.parse(addressUrl);String host=u.getHost();
            if(host!=null){
                // Always distinguish unencrypted HTTP. Full URL is available on tap.
                display=("http".equals(u.getScheme())?"http://":"")+host+(u.getPort()!=-1?":"+u.getPort():"");
            }
        }
        if(!display.contentEquals(address.getText()))address.setText(display);
    }
    private void showAddress(String url){
        addressUrl=url==null?"":url;
        if(!address.hasFocus())updateAddress();
    }
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        themeMode=Math.max(0,Math.min(3,getPreferences(MODE_PRIVATE).getInt("theme_mode",0)));
        webThemeMode=Math.max(0,Math.min(3,getPreferences(MODE_PRIVATE).getInt("web_theme_mode",1)));
        nativeHistoryEnabled=getPreferences(MODE_PRIVATE).getBoolean("native_history",true);
        preconnectEnabled=getPreferences(MODE_PRIVATE).getBoolean("native_preconnect",false);
        bottomAddress=getPreferences(MODE_PRIVATE).getBoolean("bottom_address",false);
        compactTabsEnabled=getPreferences(MODE_PRIVATE).getBoolean("compact_tabs",false);
        readPalette();updateSystemBars();
        root=new FrameLayout(this);root.setBackgroundColor(PAPER);if(Build.VERSION.SDK_INT>=29)root.setForceDarkAllowed(false);
        chromeLayer=new LinearLayout(uiContext());chromeLayer.setOrientation(LinearLayout.VERTICAL);chromeLayer.setBackgroundColor(PAPER);
        chromeLayer.setClickable(true);
        root.setFocusableInTouchMode(true);
        toolbar=new LinearLayout(uiContext());toolbar.setGravity(Gravity.CENTER_VERTICAL);toolbar.setPadding(dp(4),0,dp(4),0);
        home=icon("home","Главная",()->apply(command(reuseTabs?"home_reuse":"home",active,""),true));
        home.setId(0x1020104);
        toolbar.addView(home,new LinearLayout.LayoutParams(dp(48),dp(48)));
        LinearLayout field=new LinearLayout(uiContext());addressField=field;field.setOrientation(LinearLayout.HORIZONTAL);field.setGravity(Gravity.CENTER_VERTICAL);field.setBackground(shape(FIELD,24));
        address=new EditText(uiContext());address.setId(0x1020101);address.setSingleLine(true);address.setTextSize(15);
        address.setTextColor(INK);address.setHintTextColor(MUTED);address.setHint("Поиск или адрес");
        address.setBackgroundColor(Color.TRANSPARENT);address.setPadding(dp(14),0,dp(2),0);
        address.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        address.setImeOptions(EditorInfo.IME_ACTION_GO|EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        address.setSelectAllOnFocus(true);address.setEllipsize(TextUtils.TruncateAt.END);
        address.setOnEditorActionListener((v,action,event)->{
            if(action==EditorInfo.IME_ACTION_GO||(event!=null&&event.getKeyCode()==KeyEvent.KEYCODE_ENTER&&event.getAction()==KeyEvent.ACTION_UP)){navigate();return true;}return false;
        });
        field.addView(address,new LinearLayout.LayoutParams(0,dp(46),1));
        go=icon("reload","Обновить",()->{if(address.hasFocus())navigate();else{WebView w=current();if(w!=null)reloadFresh(w);}});
        go.setId(0x1020102);field.addView(go,new LinearLayout.LayoutParams(dp(44),dp(46)));
        LinearLayout.LayoutParams fieldParams=new LinearLayout.LayoutParams(0,dp(46),1);fieldParams.setMargins(0,0,dp(2),0);toolbar.addView(field,fieldParams);
        tabCount=icon("tabs","Вкладки",this::showTabs);tabCount.setId(0x1020106);
        tabCount.setOnLongClickListener(v->{apply(command("new",0,""),true);return true;});
        overflow=icon("more","Меню",this::menu);overflow.setId(0x1020107);
        toolbar.addView(tabCount,new LinearLayout.LayoutParams(dp(48),dp(48)));
        toolbar.addView(overflow,new LinearLayout.LayoutParams(dp(44),dp(48)));
        address.setOnFocusChangeListener((v,focused)->{
            if(changingFocus)return;
            updateAddress();
            if(focused)address.selectAll();
            go.setGlyph(focused?"go":"reload",focused?"Перейти":"Обновить");
        });
        toolbar.setId(0x102010b);chromeLayer.addView(toolbar,new LinearLayout.LayoutParams(-1,dp(56)));
        progress=new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);progress.setMax(100);
        progress.setProgressTintList(ColorStateList.valueOf(ACCENT));
        progress.setProgressBackgroundTintList(ColorStateList.valueOf(FIELD));
        progress.setVisibility(View.INVISIBLE);
        chromeLayer.addView(progress,new LinearLayout.LayoutParams(-1,dp(2)));
        // Keep the WebView's measured viewport constant. Both chrome and page are
        // composited layers; translation does not request layout or resize the web page.
        content=new FrameLayout(this);
        root.addView(content,new FrameLayout.LayoutParams(-1,-1));
        root.addView(chromeLayer,new FrameLayout.LayoutParams(-1,-2,Gravity.TOP));
        if(compactTabsEnabled)ensureCompactStrip();
        configureChromePlacement();
        positionChrome(1f);
        setContentView(root);root.requestFocus();
        webOnly=getPreferences(MODE_PRIVATE).getBoolean("web_only",true);
        homeUrl=getPreferences(MODE_PRIVATE).getString("home_url",DEFAULT_HOME);
        if(!EXPRESS.equals(homeUrl)&&!allowed(homeUrl))homeUrl=DEFAULT_HOME;
        searchEngine=Math.max(0,Math.min(3,getPreferences(MODE_PRIVATE).getInt("search_engine",0)));
        startupMode=Math.max(0,Math.min(2,getPreferences(MODE_PRIVATE).getInt("startup_mode",getPreferences(MODE_PRIVATE).getBoolean("restore_session",true)?0:1)));
        adMode=Math.max(0,Math.min(2,getPreferences(MODE_PRIVATE).getInt("ad_mode",getPreferences(MODE_PRIVATE).getBoolean("ad_block",true)?1:0)));
        cosmeticAds=getPreferences(MODE_PRIVATE).getBoolean("ad_cosmetic",false);
        loadAdExceptions();
        reuseTabs=getPreferences(MODE_PRIVATE).getBoolean("reuse_tabs",true);
        command("home_setting",0,homeUrl);command("search_setting",searchEngine,webOnly?"web":"normal");
        swipeReveal=getPreferences(MODE_PRIVATE).getBoolean("swipe_reveal",false);
        chromeHidden=swipeReveal;settleChrome();
        for(String url:getPreferences(MODE_PRIVATE).getStringSet("quick_sites",Collections.emptySet())){
            if(quickSites.size()<6&&allowed(url)&&url.length()<=2048)quickSites.add(url);
        }
        loadSiteCacheModes();
        int mode=getPreferences(MODE_PRIVATE).getInt("performance_mode",getPreferences(MODE_PRIVATE).getBoolean("memory_saver",false)?1:0);
        memorySaver=mode==1;speedMode=mode==2;
        memoryManager=(ActivityManager)getSystemService(ACTIVITY_SERVICE);
        if(memoryManager!=null){memoryClass=memoryManager.getMemoryClass();lowRamDevice=memoryManager.isLowRamDevice();}
        liveBudget=desiredBudget();
        batterySaver=getPreferences(MODE_PRIVATE).getBoolean("battery_saver",false);
        lightLoading=getPreferences(MODE_PRIVATE).getBoolean("light_loading",false);
        // Defer reading and validating the saved library until first use.
        // The active page can start navigating without parsing up to 220 records.
        Intent launchIntent=getIntent();
        boolean widgetLaunch=RustyWidgets.widgetIntent(launchIntent);
        String widgetUrl=widgetLaunch?RustyWidgets.resolveLink(this,launchIntent):null;
        if(widgetLaunch){
            JSONObject initial=startupMode==0?command("restore",0,getPreferences(MODE_PRIVATE).getString("session","")):command("reset_express",0,"");
            if(widgetUrl!=null&&allowed(widgetUrl)){
                JSONObject next=command(reuseTabs?"navigate_reuse":"navigate",initial.optInt("active"),widgetUrl);
                apply(next,true);
            }else if(RustyWidgets.ACTION_EXPRESS.equals(launchIntent.getAction())){
                apply(command("express",0,""),true);
            }else{
                apply(initial,false);
                if(RustyWidgets.ACTION_LINK.equals(launchIntent.getAction()))Toast.makeText(this,"Ссылка больше не сохранена",Toast.LENGTH_SHORT).show();
                else root.post(()->handleWidgetIntent(launchIntent));
            }
            setIntent(new Intent(this,MainActivity.class).setAction(Intent.ACTION_MAIN));
        }else if(startupMode==2)apply(command("reset_express",0,""),true);
        else if(startupMode==1)apply(command("reset",0,""),true);
        else apply(command("restore",0,getPreferences(MODE_PRIVATE).getString("session","")),false);
        // Migration only: remove legacy screenshot files off the UI path.
        root.post(()->{
            java.io.File old=new java.io.File(getCacheDir(),"quick-preview");
            if(old.isDirectory())new Thread(()->{
                java.io.File[] files=old.listFiles();
                if(files!=null)for(java.io.File file:files)if(file.isFile())file.delete();
                old.delete();
            },"rowser-cache-migration").start();
        });
        if(expressView!=null)root.post(()->{if(!destroyed&&expressView!=null)reportFullyDrawn();});
    }
    @Override protected void onNewIntent(Intent intent){
        super.onNewIntent(intent);
        if(RustyWidgets.widgetIntent(intent)){
            handleWidgetIntent(intent);
            setIntent(new Intent(this,MainActivity.class).setAction(Intent.ACTION_MAIN));
        }else setIntent(intent);
    }
    private void handleWidgetIntent(Intent intent){
        if(destroyed||!RustyWidgets.widgetIntent(intent))return;
        closeSettings();exitVideo();closeFind(false);
        String action=intent.getAction();
        if(RustyWidgets.ACTION_LINK.equals(action)){
            String url=RustyWidgets.resolveLink(this,intent);
            if(url!=null&&allowed(url))apply(command(reuseTabs?"navigate_reuse":"navigate",active,url),true);
            else Toast.makeText(this,"Ссылка больше не сохранена",Toast.LENGTH_SHORT).show();
        }else if(RustyWidgets.ACTION_EXPRESS.equals(action))apply(command("express",0,""),true);
        else if(RustyWidgets.ACTION_BOOKMARKS.equals(action))showLibrary(true);
        else if(RustyWidgets.ACTION_SEARCH.equals(action)){
            chromeHidden=false;settleChrome();address.requestFocus();address.setText("");
            address.post(()->{
                if(!destroyed&&address.hasFocus()){
                    InputMethodManager ime=(InputMethodManager)getSystemService(INPUT_METHOD_SERVICE);
                    if(ime!=null)ime.showSoftInput(address,InputMethodManager.SHOW_IMPLICIT);
                }
            });
        }
    }
    private WebView current(){return views.get(active);}
    private View gesturePage(){return expressView!=null?expressView:current();}
    private void navigateBack(){
        WebView page=current();
        if(page!=null&&page.canGoBack()){navigateNativeHistory(page,-1);return;}
        if(restoreLive(false))return;
        if(page!=null&&fromExpress.remove(active)){apply(command("express",0,""),true);return;}
        // At the beginning of history, stay in the browser.
    }
    // Only the exact page is eligible. YouTube may redirect its homepage between
    // www and m; allow that specific alias, never generic cross-site redirects.
    private String cacheAddress(String raw){
        if(!allowed(raw))return "";
        Uri u=Uri.parse(raw);String host=u.getHost();if(host==null)return "";
        String path=u.getEncodedPath();if(path==null||path.isEmpty())path="/";
        if(("www.youtube.com".equalsIgnoreCase(host)||"m.youtube.com".equalsIgnoreCase(host)||"youtube.com".equalsIgnoreCase(host))&&"/".equals(path)&&u.getEncodedQuery()==null&&u.getEncodedFragment()==null)host="www.youtube.com";
        return u.getScheme().toLowerCase(Locale.ROOT)+"://"+host.toLowerCase(Locale.ROOT)+(u.getPort()==-1?"":":"+u.getPort())+path+
            (u.getEncodedQuery()==null?"":"?"+u.getEncodedQuery())+(u.getEncodedFragment()==null?"":"#"+u.getEncodedFragment());
    }
    private String quickKey(String url){
        return quickKeyForAddress(cacheAddress(url));
    }
    private String quickKeyForAddress(String address){
        if(address.isEmpty())return null;
        for(String saved:quickSites)if(address.equals(cacheAddress(saved)))return saved;
        return null;
    }
    private void persistQuickSites(){getPreferences(MODE_PRIVATE).edit().putStringSet("quick_sites",new HashSet<>(quickSites)).apply();}
    private AlertDialog toggleQuick(String url){
        if(!allowed(url)||url.length()>2048)return null;
        String old=quickKey(url);
        if(old!=null){
            quickSites.remove(old);persistQuickSites();nativeRecent(3,cacheAddress(old));
            for(WebView page:views.values())if(old.equals(cacheKeys.get(page)))normalCache(page);
            if(expressView!=null){removeExpress();showExpress();}
            return null;
        }
        if(quickSites.size()>=6){Toast.makeText(this,"Не более шести страниц с быстрым открытием",Toast.LENGTH_SHORT).show();return null;}
        return dialogBuilder().setTitle("⚡ Быстрое открытие")
            .setMessage("При следующем открытии использовать ранее кешированные ресурсы, даже если срок их свежести истёк? Если ресурса нет в кеше, он загрузится из сети. Содержимое может быть устаревшим. Обновить страницу можно вручную.")
            .setNegativeButton("Отмена",null).setPositiveButton("Включить",(d,i)->{
                quickSites.add(url);persistQuickSites();
                if(expressView!=null){removeExpress();showExpress();}
            }).show();
    }
    private boolean urlMatches(String key,String url){return key!=null&&url!=null&&!cacheAddress(key).isEmpty()&&cacheAddress(key).equals(cacheAddress(url));}
    private void cacheMode(WebView page,int mode){
        WebSettings settings=page.getSettings();
        if(settings.getCacheMode()!=mode)settings.setCacheMode(mode);
    }
    private void normalCache(WebView page){
        cacheKeys.remove(page);recentCacheViews.remove(page);pendingGet.remove(page);
        cacheMode(page,WebSettings.LOAD_DEFAULT);
    }
    private void loadSiteCacheModes(){
        for(String row:getPreferences(MODE_PRIVATE).getStringSet("site_cache_modes",Collections.emptySet())){
            if(siteCacheModes.size()>=SITE_CACHE_LIMIT)break;
            if(row.length()<3||row.charAt(1)!='|')continue;
            int mode=row.charAt(0)-'0';String origin=row.substring(2);
            if((mode==1||mode==2)&&origin.equals(nativeCacheOrigin(origin)))siteCacheModes.put(origin,mode);
        }
    }
    private int siteCacheMode(String url){
        if(siteCacheModes.isEmpty())return 0;
        String origin=nativeCacheOrigin(url);
        Integer mode=siteCacheModes.get(origin);return mode==null?0:mode;
    }
    private void setSiteCacheMode(String url,int mode){
        String origin=nativeCacheOrigin(url);if(origin==null||mode<0||mode>2)return;
        if(mode==0)siteCacheModes.remove(origin);
        else{
            if(!siteCacheModes.containsKey(origin)&&siteCacheModes.size()>=SITE_CACHE_LIMIT){
                Toast.makeText(this,"Лимит: 24 сайта. Удалите старое правило.",Toast.LENGTH_SHORT).show();return;
            }
            siteCacheModes.put(origin,mode);
        }
        HashSet<String> rows=new HashSet<>();
        for(Map.Entry<String,Integer> e:siteCacheModes.entrySet())rows.add(e.getValue()+"|"+e.getKey());
        getPreferences(MODE_PRIVATE).edit().putStringSet("site_cache_modes",rows).apply();
        // Cancel a recent override immediately when the user asks for HTTP policy;
        // the explicit lightning override is a separate setting.
        if(mode==1)for(WebView w:views.values())if(origin.equals(nativeCacheOrigin(w.getUrl()==null?"":w.getUrl()))&&recentCacheViews.contains(w))normalCache(w);
    }
    private void prepareCache(WebView page,String url){prepareCache(page,url,true);}
    private void prepareCache(WebView page,String url,boolean explicit){
        cacheKeys.remove(page);recentCacheViews.remove(page);pendingGet.remove(page);
        String address=cacheAddress(url);
        if(address.isEmpty()){knownGet.remove(page);cacheMode(page,WebSettings.LOAD_DEFAULT);return;}
        knownGet.put(page,url);
        String key=quickKeyForAddress(address);
        int site=siteCacheMode(url);
        // No JNI recent-index lookup on a normal native link or in memory saver.
        boolean recent=key==null&&!memorySaver&&site!=1&&(site==2||explicit)&&nativeRecent(0,address);
        int policy=nativeCachePolicy(site,key!=null,recent,memorySaver,explicit);
        if(policy==2){cacheKeys.put(page,key);cacheMode(page,WebSettings.LOAD_CACHE_ELSE_NETWORK);}
        else if(policy==1){cacheKeys.put(page,url);recentCacheViews.add(page);cacheMode(page,WebSettings.LOAD_CACHE_ELSE_NETWORK);}
        else{if(!memorySaver&&site!=1)pendingGet.put(page,address);cacheMode(page,WebSettings.LOAD_DEFAULT);}
    }
    private void siteCacheSettings(String url){
        String origin=nativeCacheOrigin(url==null?"":url);
        if(origin==null)return;
        dialogBuilder().setTitle("Кэш сайта: "+origin)
            .setSingleChoiceItems(SITE_CACHE_NAMES,siteCacheMode(url),(d,i)->{
                d.dismiss();
                if(i==2)dialogBuilder().setTitle("Приоритет недавнего кэша")
                    .setMessage("Для ранее успешно загруженных GET-адресов этого сайта до 90 секунд может использоваться устаревший ответ. Новые адреса загружаются по правилам HTTP. Обновить страницу можно вручную. Режим экономии памяти отключает этот приоритет. Не рекомендуется для банков и личных кабинетов.")
                    .setNegativeButton("Отмена",null).setPositiveButton("Включить",(x,k)->setSiteCacheMode(url,2)).show();
                else setSiteCacheMode(url,i);
            }).setNegativeButton("Отмена",null).show();
    }
    private void siteCacheList(){
        ArrayList<String> origins=new ArrayList<>(siteCacheModes.keySet());
        ArrayList<String> labels=new ArrayList<>();
        String currentUrl=addressUrl;
        boolean hasCurrent=nativeCacheOrigin(currentUrl)!=null;
        if(hasCurrent)labels.add("Текущий сайт");
        for(String origin:origins)labels.add(origin+" · "+SITE_CACHE_NAMES[siteCacheModes.get(origin)]);
        if(labels.isEmpty()){dialogBuilder().setTitle("Кэш отдельных сайтов").setMessage("Откройте сайт, чтобы настроить правила его кэширования.").setPositiveButton("OK",null).show();return;}
        dialogBuilder().setTitle("Кэш отдельных сайтов").setItems(labels.toArray(new String[0]),(d,i)->siteCacheSettings(hasCurrent&&i==0?currentUrl:origins.get(i-(hasCurrent?1:0))))
            .setNegativeButton("Закрыть",null).show();
    }
    private void reloadFresh(WebView page){
        // Native reload with standard cache validation, rather than carrying the
        // cache-first override into the refresh. Cacheable new responses can be stored.
        PageView tracked=(PageView)page;tracked.adDocument(page.getUrl());tracked.preparePosition(page.getUrl(),true);
        normalCache(page);page.reload();
    }
    private void ensureWebEngine(){
        if(webEngineInitialized)return;
        WebView.setWebContentsDebuggingEnabled(false);
        CookieManager.getInstance().setAcceptCookie(true);
        webEngineInitialized=true;
    }
    private void loadShortcuts(){
        if(shortcuts!=null)return;
        String raw=getPreferences(MODE_PRIVATE).getString("express_shortcuts","");
        if(raw.isEmpty()){
            shortcuts=new JSONArray();
            for(String[] pair:new String[][]{{"Google",DEFAULT_HOME},{"YouTube","https://www.youtube.com/"},{"Яндекс","https://ya.ru/"},{"Wikipedia","https://ru.wikipedia.org/"}})shortcuts.put(shortcut(pair[0],pair[1]));
        }else shortcuts=readEntries("express_shortcuts",12);
    }
    private JSONObject shortcut(String name,String url){
        JSONObject item=new JSONObject();
        try{item.put("title",name);item.put("url",url);}catch(JSONException ignored){}
        return item;
    }
    private void saveShortcuts(){
        getPreferences(MODE_PRIVATE).edit().putString("express_shortcuts",shortcuts.toString()).apply();
        RustyWidgets.refresh(this,RustyWidgets.EXPRESS);
        if(expressView!=null){removeExpress();showExpress();}
    }
    private void editShortcut(int index){
        loadShortcuts();
        if(index<0&&shortcuts.length()>=12){Toast.makeText(this,"Не более 12 ярлыков",Toast.LENGTH_SHORT).show();return;}
        JSONObject old=index>=0?shortcuts.optJSONObject(index):null;
        LinearLayout form=new LinearLayout(uiContext());form.setOrientation(LinearLayout.VERTICAL);form.setPadding(dp(20),dp(8),dp(20),0);
        EditText name=new EditText(uiContext());name.setSingleLine(true);name.setHint("Название");name.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(60)});
        EditText url=new EditText(uiContext());url.setSingleLine(true);url.setHint("https://example.com");url.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_VARIATION_URI);
        url.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(2048)});
        if(old!=null){name.setText(old.optString("title"));url.setText(old.optString("url"));}
        else if(allowed(addressUrl)&&addressUrl.length()<=2048){url.setText(addressUrl);WebView page=current();if(page!=null)name.setText(page.getTitle());}
        form.addView(name);form.addView(url);
        AlertDialog.Builder builder=dialogBuilder().setTitle(index<0?"Добавить ярлык":"Изменить ярлык").setView(form).setPositiveButton("Сохранить",null).setNegativeButton("Отмена",null);
        if(index>=0)builder.setNeutralButton("Удалить",(d,i)->{shortcuts.remove(index);saveShortcuts();});
        AlertDialog dialog=builder.create();dialog.show();
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
            String value=url.getText().toString().trim();if(!value.contains("://")&&!value.isEmpty())value="https://"+value;
            if(value.length()>2048||!allowed(value)){url.setError("Неверный HTTP(S)-адрес");return;}
            String title=name.getText().toString().trim();if(title.isEmpty())title=Uri.parse(value).getHost();
            JSONObject item=shortcut(title,value);
            try{if(index>=0)shortcuts.put(index,item);else shortcuts.put(item);}catch(JSONException e){return;}
            dialog.dismiss();saveShortcuts();
        });
    }
    private void removeExpress(){
        if(expressSearch!=null){
            if(expressSearch.hasFocus()){
                ((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(expressSearch.getWindowToken(),0);
                expressSearch.clearFocus();
            }
            expressSearch=null;
        }
        if(expressView!=null){content.removeView(expressView);expressView=null;}
    }
    private void submitExpressSearch(){
        EditText input=expressSearch;if(input==null)return;
        String query=input.getText().toString().trim();if(query.isEmpty())return;
        JSONObject state=command(reuseTabs?"navigate_reuse":"navigate",active,query);
        if(!state.isNull("error"))return;
        ((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(input.getWindowToken(),0);
        root.requestFocus();
        apply(state,true);
    }
    private void showExpress(){
        if(expressView!=null)return;
        loadShortcuts();
        expressView=new ScrollView(uiContext());expressView.setId(0x102010c);expressView.setFillViewport(true);expressView.setBackgroundColor(PAPER);
        LinearLayout panel=new LinearLayout(uiContext());panel.setOrientation(LinearLayout.VERTICAL);panel.setPadding(dp(20),dp(44),dp(20),dp(90));
        TextView brand=label("Rusty",32,INK);brand.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));brand.setGravity(Gravity.CENTER);panel.addView(brand);
        TextView subtitle=label("Экспресс-панель",14,MUTED);subtitle.setGravity(Gravity.CENTER);panel.addView(subtitle);
        LinearLayout searchRow=new LinearLayout(uiContext());searchRow.setGravity(Gravity.CENTER_VERTICAL);searchRow.setBackground(shape(FIELD,24));
        expressSearch=new EditText(uiContext());expressSearch.setId(0x102010d);expressSearch.setSingleLine(true);expressSearch.setTextSize(15);
        expressSearch.setHint("Поиск в "+SEARCH_NAMES[searchEngine]+" или адрес");expressSearch.setTextColor(INK);expressSearch.setHintTextColor(MUTED);
        expressSearch.setBackgroundColor(Color.TRANSPARENT);expressSearch.setPadding(dp(16),0,dp(4),0);
        expressSearch.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        expressSearch.setImeOptions(EditorInfo.IME_ACTION_SEARCH|EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        expressSearch.setOnEditorActionListener((v,a,event)->{
            if(a==EditorInfo.IME_ACTION_SEARCH||a==EditorInfo.IME_ACTION_GO||(event!=null&&event.getKeyCode()==KeyEvent.KEYCODE_ENTER&&event.getAction()==KeyEvent.ACTION_UP)){submitExpressSearch();return true;}return false;
        });
        searchRow.addView(expressSearch,new LinearLayout.LayoutParams(0,dp(52),1));
        ChromeButton searchGo=icon("go","Искать",this::submitExpressSearch);searchGo.setId(0x102010e);
        searchRow.addView(searchGo,new LinearLayout.LayoutParams(dp(48),dp(52)));
        LinearLayout.LayoutParams searchParams=new LinearLayout.LayoutParams(-1,dp(52));searchParams.setMargins(0,dp(24),0,dp(20));panel.addView(searchRow,searchParams);
        for(int i=0;i<shortcuts.length()+1&&i<13;i+=2){
            LinearLayout row=new LinearLayout(uiContext());row.setGravity(Gravity.CENTER_VERTICAL);
            for(int j=i;j<Math.min(i+2,shortcuts.length()+1);j++){
                final int index=j;JSONObject item=shortcuts.optJSONObject(j);boolean add=item==null;
                LinearLayout tile=new LinearLayout(uiContext());tile.setOrientation(LinearLayout.VERTICAL);tile.setGravity(Gravity.CENTER);tile.setPadding(dp(6),dp(10),dp(6),dp(10));tile.setBackground(ripple(FIELD,18));
                String title=add?"Добавить":item.optString("title","Сайт");String url=add?"":item.optString("url");
                String initial=title.isEmpty()?"?":title.substring(0,title.offsetByCodePoints(0,1)).toUpperCase(Locale.ROOT);
                TextView mark=label(add?"+":initial,24,ACCENT);mark.setGravity(Gravity.CENTER);mark.setBackground(shape(SELECTED,16));tile.addView(mark,new LinearLayout.LayoutParams(dp(46),dp(46)));
                TextView caption=label(!add&&quickKey(url)!=null?"⚡ "+title:title,14,INK);caption.setSingleLine(true);caption.setEllipsize(TextUtils.TruncateAt.END);caption.setGravity(Gravity.CENTER);tile.addView(caption,new LinearLayout.LayoutParams(-1,dp(28)));
                tile.setContentDescription(title);tile.setOnClickListener(v->{if(add)editShortcut(-1);else apply(command(reuseTabs?"navigate_reuse":"navigate",active,url),true);});
                if(!add)tile.setOnTouchListener((v,event)->{if(event.getActionMasked()==MotionEvent.ACTION_DOWN)preconnectShortcut(url);return false;});
                if(!add)tile.setOnLongClickListener(v->{
                    dialogBuilder().setTitle(title).setItems(new String[]{"Изменить ярлык",quickKey(url)==null?"⚡ Включить быстрое открытие":"⚡ Выключить быстрое открытие"},(d,k)->{if(k==0)editShortcut(index);else toggleQuick(url);}).setNegativeButton("Отмена",null).show();return true;
                });
                LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,dp(96),1);lp.setMargins(dp(4),dp(4),dp(4),dp(4));row.addView(tile,lp);
            }
            if(row.getChildCount()==1)row.addView(new View(this),new LinearLayout.LayoutParams(0,dp(96),1));
            panel.addView(row,new LinearLayout.LayoutParams(-1,-2));
        }
        expressView.addView(panel);content.addView(expressView,new FrameLayout.LayoutParams(-1,-1));
        root.requestFocus();
    }
    private int compactHeight(){return compactTabsEnabled&&shownCount>=2&&videoView==null?dp(COMPACT_HEIGHT_DP):0;}
    private void updateChromeInsets(){
        if(content==null||chromeLayer==null)return;
        int strip=compactHeight();
        if(compactStrip!=null)compactStrip.setVisibility(strip>0?View.VISIBLE:View.GONE);
        FrameLayout.LayoutParams chrome=(FrameLayout.LayoutParams)chromeLayer.getLayoutParams();
        int gravity=bottomAddress?Gravity.BOTTOM:Gravity.TOP;
        int margin=bottomAddress?strip:0;
        if(chrome.gravity!=gravity||chrome.bottomMargin!=margin){
            chrome.gravity=gravity;chrome.bottomMargin=margin;chromeLayer.setLayoutParams(chrome);
        }
        // Only change viewport geometry at a settled transition, not every animation frame.
        FrameLayout.LayoutParams page=(FrameLayout.LayoutParams)content.getLayoutParams();
        int bottom=strip+((bottomAddress||strip>0)&&!chromeHidden&&videoView==null?chromeHeight():0);
        if(page.bottomMargin!=bottom){page.bottomMargin=bottom;content.setLayoutParams(page);}
    }
    private void configureChromePlacement(){
        if(root==null)return;
        cancelChromeAnimation();
        // Keep the address/progress/find widgets and their listeners; reorder
        // existing children rather than recreating the WebView or chrome.
        if(chromeLayer.getChildCount()>1){
            chromeLayer.removeView(progress);
            chromeLayer.addView(progress,bottomAddress?0:1,new LinearLayout.LayoutParams(-1,dp(2)));
        }
        updateChromeInsets();settleChrome();
    }
    private void setBottomAddress(boolean bottom){
        bottomAddress=bottom;getPreferences(MODE_PRIVATE).edit().putBoolean("bottom_address",bottom).apply();
        configureChromePlacement();
    }
    private void addressPlacementSettings(){
        dialogBuilder().setTitle("Расположение адресной строки")
            .setSingleChoiceItems(new String[]{"Сверху","Снизу"},bottomAddress?1:0,(d,i)->setBottomAddress(i==1))
            .setPositiveButton("Готово",null).show();
    }
    private void setCompactTabs(boolean enabled){
        compactTabsEnabled=enabled;getPreferences(MODE_PRIVATE).edit().putBoolean("compact_tabs",enabled).apply();
        if(enabled){
            ensureCompactStrip();
            JSONArray list=command("state",0,"").optJSONArray("tabs");
            if(list!=null)updateCompactTabs(list);
        }else{
            if(compactStrip!=null)root.removeView(compactStrip);
            uiHandler.removeCallbacks(compactRenderTask);compactRenderPending=false;
            compactStrip=null;compactItems=null;compactScroller=null;compactTabs=new JSONArray();compactIcons.clear();
        }
        updateChromeInsets();settleChrome();
    }
    private void compactTabsSettings(){
        dialogBuilder().setTitle("Нижняя панель вкладок")
            .setSingleChoiceItems(new String[]{"Выключена","Показывать при двух и более вкладках"},compactTabsEnabled?1:0,(d,i)->setCompactTabs(i==1))
            .setPositiveButton("Готово",null).show();
    }
    private void ensureCompactStrip(){
        if(compactStrip!=null)return;
        compactStrip=new LinearLayout(uiContext());compactStrip.setId(0x1020110);compactStrip.setGravity(Gravity.CENTER_VERTICAL);compactStrip.setPadding(dp(6),0,dp(4),0);
        compactStrip.setBackgroundColor(PAPER);
        compactScroller=new HorizontalScrollView(uiContext());compactScroller.setHorizontalScrollBarEnabled(false);
        compactItems=new LinearLayout(uiContext());compactItems.setGravity(Gravity.CENTER_VERTICAL);
        compactScroller.addView(compactItems,new FrameLayout.LayoutParams(-2,-1));
        compactStrip.addView(compactScroller,new LinearLayout.LayoutParams(0,-1,1));
        root.addView(compactStrip,new FrameLayout.LayoutParams(-1,dp(COMPACT_HEIGHT_DP),Gravity.BOTTOM));
    }
    private void updateCompactTabs(JSONArray tabs){
        if(!compactTabsEnabled)return;
        HashMap<Integer,String> oldOrigins=new HashMap<>();
        for(int i=0;i<compactTabs.length();i++){JSONObject t=compactTabs.optJSONObject(i);if(t!=null)oldOrigins.put(t.optInt("id"),tabOrigin(t.optString("url")));}
        compactTabs=tabs;
        HashSet<Integer> ids=new HashSet<>();
        for(int i=0;i<tabs.length();i++){JSONObject t=tabs.optJSONObject(i);if(t!=null){int id=t.optInt("id");ids.add(id);if(!Objects.equals(oldOrigins.get(id),tabOrigin(t.optString("url"))))compactIcons.remove(id);}}
        compactIcons.keySet().retainAll(ids);
        updateChromeInsets();renderCompactTabs();
    }
    private String tabOrigin(String url){
        if(url==null||EXPRESS.equals(url))return "";
        String origin=nativeCacheOrigin(url);return origin==null?"":origin;
    }
    private void updateCompactMetadata(int id,String key,String value){
        if(!compactTabsEnabled||value==null)return;
        for(int i=0;i<compactTabs.length();i++){
            JSONObject t=compactTabs.optJSONObject(i);if(t==null||t.optInt("id")!=id)continue;
            String old=t.optString(key);
            if(old.equals(value))return;
            if("url".equals(key)&&!tabOrigin(old).equals(tabOrigin(value)))compactIcons.remove(id);
            try{t.put(key,value);}catch(JSONException ignored){}
            requestCompactRender();return;
        }
    }
    private void updateCompactIcon(int id,WebView page,android.graphics.Bitmap icon){
        if(!compactTabsEnabled||icon==null||icon.isRecycled()||views.get(id)!=page)return;
        try{
            int size=32;android.graphics.Bitmap small=android.graphics.Bitmap.createScaledBitmap(icon,size,size,true);
            // Do not retain a provider-owned mutable bitmap or a full-size icon.
            android.graphics.Bitmap copy=small.copy(android.graphics.Bitmap.Config.ARGB_8888,false);
            if(copy==null)return;
            compactIcons.put(id,copy);
            while(compactIcons.size()>16){Iterator<Integer> it=compactIcons.keySet().iterator();it.next();it.remove();}
            requestCompactRender();
        }catch(RuntimeException ignored){}
    }
    private void requestCompactRender(){if(!compactRenderPending){compactRenderPending=true;uiHandler.postDelayed(compactRenderTask,100);}}
    private void renderCompactTabs(){renderCompactTabs(true);}
    private void renderCompactTabs(boolean revealActive){
        uiHandler.removeCallbacks(compactRenderTask);compactRenderPending=false;
        if(destroyed||!compactTabsEnabled||compactStrip==null||compactItems==null)return;
        int scrollX=compactScroller.getScrollX();
        compactStrip.setBackgroundColor(PAPER);compactItems.removeAllViews();
        while(compactStrip.getChildCount()>1)compactStrip.removeViewAt(compactStrip.getChildCount()-1);
        if(shownCount<2)return;
        View selected=null;
        for(int i=0;i<compactTabs.length();i++){
            JSONObject tab=compactTabs.optJSONObject(i);if(tab==null)continue;
            final int id=tab.optInt("id");String url=tab.optString("url"),title=tab.optString("title","Вкладка");
            boolean isActive=id==active;
            FrameLayout cell=new FrameLayout(uiContext());cell.setPadding(dp(3),dp(3),dp(3),dp(3));
            GradientDrawable circle=shape(isActive?SELECTED:FIELD,24);
            if(isActive)circle.setStroke(dp(2),ACCENT);
            FrameLayout iconBox=new FrameLayout(uiContext());iconBox.setBackground(circle);
            android.graphics.Bitmap favicon=compactIcons.get(id);
            if(favicon!=null){
                ImageView image=new ImageView(uiContext());image.setImageBitmap(favicon);image.setScaleType(ImageView.ScaleType.FIT_CENTER);
                iconBox.addView(image,new FrameLayout.LayoutParams(dp(20),dp(20),Gravity.CENTER));
            }else{
                String host=Uri.parse(url).getHost();String initial=EXPRESS.equals(url)?"⌂":host==null||host.isEmpty()?"?":host.substring(0,1).toUpperCase(Locale.ROOT);
                TextView letter=label(initial,18,isActive?ACCENT:INK);letter.setGravity(Gravity.CENTER);
                iconBox.addView(letter,new FrameLayout.LayoutParams(-1,-1));
            }
            cell.addView(iconBox,new FrameLayout.LayoutParams(dp(34),dp(34),Gravity.CENTER));
            cell.setContentDescription((isActive?"Активная вкладка: ":"Вкладка: ")+title);
            cell.setOnClickListener(v->{if(id!=active)apply(command("select",id,""),false);});
            cell.setOnLongClickListener(v->{if(shownCount>1)dialogBuilder().setTitle(title).setMessage("Закрыть вкладку?").setPositiveButton("Закрыть",(d,k)->apply(command("close",id,""),false)).setNegativeButton("Отмена",null).show();return true;});
            compactItems.addView(cell,new LinearLayout.LayoutParams(dp(46),dp(COMPACT_HEIGHT_DP)));
            if(isActive){
                selected=cell;
                if(shownCount>1){
                    TextView close=label("×",16,INK);close.setGravity(Gravity.CENTER);close.setBackground(shape(FIELD,14));
                    close.setContentDescription("Закрыть активную вкладку");
                    close.setOnClickListener(v->apply(command("close",id,""),false));
                    FrameLayout.LayoutParams cp=new FrameLayout.LayoutParams(dp(22),dp(22),Gravity.TOP|Gravity.RIGHT);cell.addView(close,cp);
                }
            }
        }
        ChromeButton add=icon("plus","Новая вкладка",()->apply(command("new",0,""),true));add.setEnabled(shownCount<tabLimit);
        compactStrip.addView(add,new LinearLayout.LayoutParams(dp(44),-1));
        compactStrip.addView(icon("up","Все вкладки",this::showTabs),new LinearLayout.LayoutParams(dp(44),-1));
        final View focus=selected;final HorizontalScrollView scroller=compactScroller;
        scroller.post(()->{if(compactScroller!=scroller)return;scroller.scrollTo(scrollX,0);if(revealActive&&focus!=null){int left=focus.getLeft(),right=focus.getRight();if(left<scroller.getScrollX())scroller.scrollTo(left,0);else if(right>scroller.getScrollX()+scroller.getWidth())scroller.scrollTo(right-scroller.getWidth(),0);}});
    }
    private int chromeHeight(){
        return dp(56)+dp(2)+(findPanel!=null&&findPanel.getVisibility()==View.VISIBLE?dp(50):0);
    }
    private void positionChrome(float fraction){
        chromeFraction=Math.max(0f,Math.min(1f,fraction));
        float offset=chromeHeight();
        chromeLayer.setTranslationY((bottomAddress?1f-chromeFraction:chromeFraction-1f)*offset);
        content.setTranslationY(bottomAddress?0:chromeFraction*offset);
    }
    private void cancelChromeAnimation(){
        ValueAnimator old=chromeAnimation;chromeAnimation=null;if(old!=null)old.cancel();
    }
    private void settleChrome(){
        cancelChromeAnimation();
        if(videoView!=null){chromeLayer.setVisibility(View.INVISIBLE);content.setTranslationY(0);updateChromeInsets();return;}
        positionChrome(chromeHidden?0f:1f);
        chromeLayer.setVisibility(chromeHidden?View.INVISIBLE:View.VISIBLE);
        updateChromeInsets();updateNav();
    }
    private void setChromeHidden(boolean hide){
        if(videoView!=null||destroyed)return;
        if(hide&&(address.hasFocus()||findTarget!=null))return;
        if(chromeHidden==hide)return;
        chromeHidden=hide;cancelChromeAnimation();
        chromeLayer.setVisibility(View.VISIBLE);
        if(!hide)updateChromeInsets();
        updateNav();
        float target=hide?0f:1f;
        if(Math.abs(target-chromeFraction)<0.001f){settleChrome();return;}
        ValueAnimator animation=ValueAnimator.ofFloat(chromeFraction,target);
        chromeAnimation=animation;
        animation.setDuration(Math.max(80L,Math.round(180f*Math.abs(target-chromeFraction))));
        animation.setInterpolator(new DecelerateInterpolator());
        animation.addUpdateListener(a->positionChrome((Float)a.getAnimatedValue()));
        animation.addListener(new AnimatorListenerAdapter(){
            @Override public void onAnimationEnd(Animator a){
                if(chromeAnimation!=a)return;
                chromeAnimation=null;
                positionChrome(target);
                chromeLayer.setVisibility(chromeHidden?View.INVISIBLE:View.VISIBLE);updateChromeInsets();
            }
        });
        animation.start();
    }
    private void panelSettings(){
        dialogBuilder().setTitle("Адресная строка")
            .setSingleChoiceItems(new String[]{"Прокрутка: вниз скрыть, вверх показать","Свайп влево или вправо: скрыть / показать"},swipeReveal?1:0,(d,i)->{
                swipeReveal=i==1;getPreferences(MODE_PRIVATE).edit().putBoolean("swipe_reveal",swipeReveal).apply();
                setChromeHidden(swipeReveal);d.dismiss();
                if(swipeReveal)Toast.makeText(this,"Свайп влево или вправо переключает видимость панели",Toast.LENGTH_LONG).show();
            }).setNegativeButton("Отмена",null).show();
    }
    private boolean touchesChrome(float x,float y){
        for(View control:new View[]{chromeLayer,compactStrip})if(control!=null&&control.isShown()){
            int[] p=new int[2];control.getLocationOnScreen(p);
            if(x>=p[0]&&x<p[0]+control.getWidth()&&y>=p[1]&&y<p[1]+control.getHeight())return true;
        }
        return false;
    }
    @Override public boolean dispatchTouchEvent(MotionEvent event){
        int action=event.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN){
            trackingGesture=false;View page=gesturePage();
            if(videoView==null&&page!=null&&findTarget==null&&!address.hasFocus()&&(expressSearch==null||!expressSearch.hasFocus())){
                int[] location=new int[2];page.getLocationOnScreen(location);
                float x=event.getRawX(),y=event.getRawY();
                if(x>=location[0]&&x<location[0]+page.getWidth()&&y>=location[1]&&y<location[1]+page.getHeight()&&!touchesChrome(x,y)){
                    trackingGesture=true;touchView=page;touchX=x;touchY=y;touchStarted=event.getEventTime();
                }
            }
        }else if(action==MotionEvent.ACTION_POINTER_DOWN||action==MotionEvent.ACTION_CANCEL){trackingGesture=false;touchView=null;}
        boolean handled=super.dispatchTouchEvent(event);
        if(action==MotionEvent.ACTION_UP){
            if(trackingGesture&&touchView==gesturePage()&&videoView==null&&findTarget==null&&(expressSearch==null||!expressSearch.hasFocus())
                    &&event.getEventTime()-touchStarted<900){
                float dx=event.getRawX()-touchX,dy=event.getRawY()-touchY;
                boolean horizontal=Math.abs(dx)>dp(64)&&Math.abs(dx)>Math.abs(dy)*1.5f;
                boolean vertical=Math.abs(dy)>dp(40)&&Math.abs(dy)>Math.abs(dx)*1.5f;
                if(horizontal&&swipeReveal)setChromeHidden(!chromeHidden);
                // Allow a deliberate upward swipe even at the bottom of a short page,
                // so the last 58dp of the stable viewport can always be exposed.
                else if(vertical&&dy<0&&!swipeReveal)setChromeHidden(true);
                else if(vertical&&dy>0&&!swipeReveal)setChromeHidden(false);
            }
            trackingGesture=false;touchView=null;
        }
        return handled;
    }
    private void ensureBookmarks(){
        if(!bookmarksLoaded){bookmarks=readEntries("bookmarks",BOOKMARK_LIMIT);bookmarksLoaded=true;}
    }
    private void ensureHistory(){
        if(!historyLoaded){historyEntries=readEntries("history",HISTORY_LIMIT);historyLoaded=true;}
    }
    private JSONArray readEntries(String key,int max){
        JSONArray result=new JSONArray();
        try{
            String raw=getPreferences(MODE_PRIVATE).getString(key,"[]");
            if(raw.length()>600000)return result;
            JSONArray input=new JSONArray(raw);
            for(int i=0;i<input.length()&&result.length()<max;i++){
                JSONObject entry=input.optJSONObject(i);if(entry==null)continue;
                String url=entry.optString("url");if(url.length()<=2048&&allowed(url))result.put(entry);
            }
        }catch(JSONException ignored){}
        return result;
    }
    private void queueSave(){
        if(destroyed||savePending||(!sessionDirty&&!historyDirty&&!bookmarksDirty))return;
        savePending=true;uiHandler.postDelayed(saveTask,1200);
    }
    private void saveLocal(){
        if(root==null||(!sessionDirty&&!historyDirty&&!bookmarksDirty))return;
        android.content.SharedPreferences.Editor edit=getPreferences(MODE_PRIVATE).edit();
        boolean changed=false,refreshBookmarks=bookmarksDirty;
        if(sessionDirty){
            // Rust already returns valid JSON; no redundant Java decode/encode.
            String snapshot=nativeCommand("state",0,"");
            if(snapshot!=null){edit.putString("session",snapshot);sessionDirty=false;changed=true;}
        }
        if(bookmarksDirty){edit.putString("bookmarks",bookmarks.toString());bookmarksDirty=false;changed=true;}
        if(historyDirty){edit.putString("history",historyEntries.toString());historyDirty=false;changed=true;}
        if(changed)edit.apply();
        if(refreshBookmarks)RustyWidgets.refreshBookmarks(this);
    }
    private void sessionChanged(){sessionDirty=true;queueSave();}
    private void historyChanged(){historyDirty=true;queueSave();}
    private void bookmarksChanged(){bookmarksDirty=true;queueSave();}
    private JSONObject entry(String url,String title){
        JSONObject item=new JSONObject();
        try{item.put("url",url);item.put("title",title==null||title.isEmpty()?url:title.substring(0,Math.min(title.length(),240)));item.put("time",System.currentTimeMillis());}catch(JSONException ignored){}
        return item;
    }
    private int entryIndex(JSONArray entries,String url){
        for(int i=0;i<entries.length();i++){JSONObject item=entries.optJSONObject(i);if(item!=null&&url.equals(item.optString("url")))return i;}return -1;
    }
    private JSONArray prepend(JSONArray entries,JSONObject item,int limit){
        JSONArray next=new JSONArray();next.put(item);String url=item.optString("url");
        for(int i=0;i<entries.length()&&next.length()<limit;i++){
            JSONObject old=entries.optJSONObject(i);if(old!=null&&!url.equals(old.optString("url")))next.put(old);
        }return next;
    }
    private void rememberPage(WebView page,String url){
        if(!allowed(url)||url.length()>2048)return;
        ensureHistory();String title=page.getTitle();
        JSONObject first=historyEntries.optJSONObject(0);
        // onPageFinished may fire repeatedly for the same document. Don't rebuild
        // the entire history or write preferences for identical notifications.
        String normalized=title==null||title.isEmpty()?url:title.substring(0,Math.min(title.length(),240));
        if(first!=null&&url.equals(first.optString("url"))&&normalized.equals(first.optString("title")))return;
        historyEntries=prepend(historyEntries,entry(url,title),HISTORY_LIMIT);historyChanged();
    }
    private void toggleBookmark(){
        ensureBookmarks();if(!allowed(addressUrl)||addressUrl.length()>2048)return;
        int old=entryIndex(bookmarks,addressUrl);
        if(old>=0){bookmarks.remove(old);Toast.makeText(this,"Закладка удалена",Toast.LENGTH_SHORT).show();}
        else{bookmarks=prepend(bookmarks,entry(addressUrl,current()==null?"":current().getTitle()),BOOKMARK_LIMIT);Toast.makeText(this,"Закладка сохранена",Toast.LENGTH_SHORT).show();}
        bookmarksChanged();
    }
    private void showLibrary(boolean stars){
        if(stars)ensureBookmarks();else ensureHistory();
        JSONArray entries=stars?bookmarks:historyEntries;
        AlertDialog.Builder builder=dialogBuilder().setTitle(stars?"Закладки":"История").setNegativeButton("Закрыть",null);
        if(entries.length()==0){builder.setMessage("Пока пусто").show();return;}
        ListView list=new ListView(uiContext());list.setDivider(null);list.setPadding(dp(12),dp(4),dp(12),dp(4));list.setClipToPadding(false);
        list.setAdapter(new BaseAdapter(){
            public int getCount(){return entries.length();}
            public Object getItem(int position){return entries.optJSONObject(position);}
            public long getItemId(int position){return position;}
            public View getView(int position,View convert,android.view.ViewGroup parent){
                LinearLayout row;
                if(convert==null){
                    row=new LinearLayout(MainActivity.this.uiContext());row.setPadding(dp(6),dp(4),dp(6),dp(4));
                    LinearLayout card=new LinearLayout(MainActivity.this.uiContext());card.setOrientation(LinearLayout.VERTICAL);card.setPadding(dp(14),dp(10),dp(14),dp(10));card.setBackground(shape(FIELD,14));
                    TextView title=label("",15,INK);title.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));title.setMaxLines(2);title.setEllipsize(TextUtils.TruncateAt.END);
                    TextView domain=label("",12,MUTED);domain.setSingleLine(true);domain.setEllipsize(TextUtils.TruncateAt.END);
                    card.addView(title);card.addView(domain);row.addView(card,new LinearLayout.LayoutParams(-1,-2));row.setTag(new TextView[]{title,domain});
                }else row=(LinearLayout)convert;
                JSONObject item=entries.optJSONObject(position);String url=item.optString("url"),host=Uri.parse(url).getHost();
                TextView[] fields=(TextView[])row.getTag();fields[0].setText(item.optString("title",url));fields[1].setText(host==null?url:host);return row;
            }
        });
        builder.setView(list);
        builder.setNeutralButton(stars?"Удалить закладку":"Очистить историю",(d,i)->{
            if(stars){
                String[] items=new String[entries.length()];for(int j=0;j<items.length;j++)items[j]=entries.optJSONObject(j).optString("title");
                dialogBuilder().setTitle("Удалить закладку").setItems(items,(x,j)->{bookmarks.remove(j);bookmarksChanged();showLibrary(true);}).setNegativeButton("Отмена",null).show();
            }else dialogBuilder().setMessage("Удалить историю посещений?").setNegativeButton("Отмена",null).setPositiveButton("Удалить",(x,j)->{historyEntries=new JSONArray();historyChanged();}).show();
        });
        AlertDialog dialog=builder.create();
        list.setOnItemClickListener((parent,view,position,id)->{dialog.dismiss();apply(command(reuseTabs?"navigate_reuse":"navigate",active,entries.optJSONObject(position).optString("url")),true);});
        dialog.show();
    }
    private void download(String url,String ua,String disposition,String mime){
        if(!allowed(url)){Toast.makeText(this,"Этот формат загрузки не поддерживается",Toast.LENGTH_SHORT).show();return;}
        if(Build.VERSION.SDK_INT<29){Toast.makeText(this,"Загрузка в общую папку доступна с Android 10",Toast.LENGTH_LONG).show();return;}
        String guessed=URLUtil.guessFileName(url,disposition,mime).replaceAll("[\\\\/\\p{Cntrl}]","_");
        if(guessed.length()>120)guessed=guessed.substring(0,120);
        final String filename=guessed.isEmpty()||guessed.equals(".")||guessed.equals("..")?"download":guessed;
        dialogBuilder().setTitle("Скачать файл?").setMessage(filename+"\n"+Uri.parse(url).getHost())
            .setNegativeButton("Отмена",null).setPositiveButton("Скачать",(d,i)->{
                try{
                    DownloadManager.Request request=new DownloadManager.Request(Uri.parse(url));
                    request.setTitle(filename).setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
                    if(mime!=null&&!mime.isEmpty())request.setMimeType(mime);
                    if(ua!=null&&!ua.isEmpty())request.addRequestHeader("User-Agent",ua);
                    // Do not forward browser cookies or authorization across download redirects.
                    request.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS,System.currentTimeMillis()+"-"+filename);
                    ((DownloadManager)getSystemService(DOWNLOAD_SERVICE)).enqueue(request);
                    Toast.makeText(this,"Загрузка началась",Toast.LENGTH_SHORT).show();
                }catch(RuntimeException e){Toast.makeText(this,"Не удалось начать загрузку",Toast.LENGTH_LONG).show();}
            }).show();
    }
    private void showDownloads(){
        try{startActivity(new Intent(DownloadManager.ACTION_VIEW_DOWNLOADS));}
        catch(android.content.ActivityNotFoundException e){Toast.makeText(this,"Системный менеджер загрузок недоступен",Toast.LENGTH_SHORT).show();}
    }
    private void enterVideo(WebView owner,View view,WebChromeClient.CustomViewCallback callback){
        if(owner!=current()||videoView!=null||destroyed||view.getParent()!=null){callback.onCustomViewHidden();return;}
        closeFind(false);address.clearFocus();videoOwner=owner;videoView=view;videoCallback=callback;
        settleChrome();progress.setVisibility(View.INVISIBLE);
        view.setBackgroundColor(Color.BLACK);content.addView(view,new FrameLayout.LayoutParams(-1,-1));
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_FULLSCREEN|View.SYSTEM_UI_FLAG_HIDE_NAVIGATION|View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
    }
    private void exitVideo(){
        if(videoView==null)return;
        View view=videoView;WebChromeClient.CustomViewCallback callback=videoCallback;
        videoView=null;videoOwner=null;videoCallback=null;content.removeView(view);
        updateSystemBars();
        settleChrome();
        if(callback!=null)callback.onCustomViewHidden();
    }
    private boolean allowed(String u){return u!=null&&nativeAllowed(u);}
    private void navigate(){
        JSONObject state=command(reuseTabs?"navigate_reuse":"navigate",active,address.getText().toString());
        if(!state.isNull("error"))return;
        ((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(address.getWindowToken(),0);
        changingFocus=true;address.clearFocus();changingFocus=false;go.setGlyph("reload","Обновить");apply(state,true);
    }
    private void copyLink(String url){
        if(!allowed(url))return;
        ClipboardManager clipboard=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);
        if(clipboard!=null){clipboard.setPrimaryClip(ClipData.newPlainText("URL",url));Toast.makeText(this,"Адрес скопирован",Toast.LENGTH_SHORT).show();}
    }
    private void shareLink(String url){
        if(!allowed(url))return;
        Intent intent=new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT,url);
        startActivity(Intent.createChooser(intent,"Поделиться ссылкой"));
    }
    private void pasteAndGo(){
        ClipboardManager clipboard=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);
        ClipData data=clipboard==null?null:clipboard.getPrimaryClip();
        if(data==null||data.getItemCount()==0){Toast.makeText(this,"Буфер обмена пуст",Toast.LENGTH_SHORT).show();return;}
        CharSequence value=data.getItemAt(0).getText();
        if(value==null&&data.getItemAt(0).getUri()!=null)value=data.getItemAt(0).getUri().toString();
        if(value==null||value.length()>8192||value.toString().trim().isEmpty()){Toast.makeText(this,"Нет подходящего текста в буфере",Toast.LENGTH_SHORT).show();return;}
        JSONObject state=command(reuseTabs?"navigate_reuse":"navigate",active,value.toString());
        if(state.isNull("error"))apply(state,true);
    }
    private void linkMenu(WebView source,String url){
        if(destroyed||source!=current()||!allowed(url))return;
        TextView preview=label(url,13,MUTED);preview.setMaxLines(3);preview.setEllipsize(TextUtils.TruncateAt.END);preview.setPadding(dp(24),dp(8),dp(24),dp(4));
        String[] actions={"Открыть в новой вкладке","Открыть и перейти","Копировать ссылку","Поделиться ссылкой"};
        dialogBuilder().setTitle("Ссылка").setView(preview).setItems(actions,(d,i)->{
            if(destroyed||source!=current())return;
            if(i==0){openBackground(url);}
            else if(i==1){apply(command("open_link",0,url),true);}
            else if(i==2){copyLink(url);}else if(i==3){shareLink(url);}
        }).setNegativeButton("Отмена",null).show();
    }
    private void openBackground(String url){
        JSONObject state=command("open_background",0,url);
        if(!state.isNull("error"))return;
        JSONArray list=state.optJSONArray("tabs");if(list==null||list.length()==0)return;
        JSONObject tab=list.optJSONObject(list.length()-1);if(tab==null)return;
        int id=tab.optInt("id");String target=tab.optString("url");
        tabLimit=state.optInt("max_tabs",tabLimit);
        if(shownCount!=list.length()){shownCount=list.length();tabCount.setCount(shownCount);}
        updateCompactTabs(list);
        // Leave focus, scroll, chrome and active page untouched.
        if(!memorySaver&&liveBudget>1&&allowed(target)&&!views.containsKey(id)){
            int room=liveBudget-nativeHistoryReserved;
            if(room<=1){scheduleMemorySample();sessionChanged();Toast.makeText(this,"Вкладка добавлена (экономия памяти)",Toast.LENGTH_SHORT).show();return;}
            trimResidents(room-1);
            WebView page=createView(id);views.put(id,page);touchTab(id);loadingInBackground.add(page);
            page.setId(View.NO_ID);page.setVisibility(View.INVISIBLE);
            content.addView(page,0,new FrameLayout.LayoutParams(-1,-1));
            loadPositioned(page,target,true);
        }
        enforceMemoryBudget();scheduleMemorySample();sessionChanged();
        Toast.makeText(this,views.containsKey(id)?"Вкладка загружается в фоне":"Вкладка добавлена (экономия памяти)",Toast.LENGTH_SHORT).show();
    }
    private void imageAction(WebView source,String url,boolean save){
        if(destroyed||source!=current()||!allowed(url))return;
        if(save&&Build.VERSION.SDK_INT<29){Toast.makeText(this,"Сохранение в галерею доступно с Android 10",Toast.LENGTH_LONG).show();return;}
        if(imageBusy){Toast.makeText(this,"Дождитесь окончания предыдущей загрузки изображения",Toast.LENGTH_SHORT).show();return;}
        imageBusy=true;
        final String ua=source.getSettings().getUserAgentString();
        Toast.makeText(this,save?"Сохранение изображения…":"Копирование изображения…",Toast.LENGTH_SHORT).show();
        imageWorker.execute(()->{
            ImageFiles.Image image=null;String error=null;
            try{
                image=ImageFiles.fetch(getApplicationContext(),url,ua);
                if(save)ImageFiles.saveToPictures(getApplicationContext(),image);
            }catch(java.io.IOException|RuntimeException e){
                error=e instanceof java.io.IOException?e.getMessage():"Не удалось обработать изображение";
            }
            final ImageFiles.Image result=image;
            final String failure=error;
            if(save||failure!=null){if(result!=null)result.file.delete();}
            if(!save&&failure==null&&result!=null)ImageFiles.prune(getApplicationContext(),result.file);
            runOnUiThread(()->{
                imageBusy=false;
                if(destroyed){if(!save&&result!=null)result.file.delete();return;}
                if(failure!=null||result==null){Toast.makeText(this,failure==null?"Не удалось получить изображение":failure,Toast.LENGTH_LONG).show();return;}
                if(save){Toast.makeText(this,"Сохранено в Pictures/Rowser",Toast.LENGTH_SHORT).show();return;}
                try{
                    ClipboardManager clipboard=(ClipboardManager)getSystemService(Context.CLIPBOARD_SERVICE);
                    if(clipboard==null)throw new IllegalStateException();
                    clipboard.setPrimaryClip(ClipData.newUri(getContentResolver(),"Изображение",result.clipboardUri()));
                    if(Build.VERSION.SDK_INT<33)Toast.makeText(this,"Изображение скопировано",Toast.LENGTH_SHORT).show();
                }catch(RuntimeException e){result.file.delete();Toast.makeText(this,"Не удалось скопировать изображение",Toast.LENGTH_LONG).show();}
            });
        });
    }
    private void imageMenu(WebView source,String image,String link){
        if(destroyed||source!=current()||!allowed(image))return;
        TextView preview=label(image,13,MUTED);preview.setMaxLines(3);preview.setEllipsize(TextUtils.TruncateAt.END);preview.setPadding(dp(24),dp(8),dp(24),dp(4));
        boolean linked=allowed(link);
        String[] actions=linked?new String[]{"Копировать изображение","Скачать изображение","Копировать адрес изображения","Открыть изображение в новой вкладке","Открыть ссылку в новой вкладке","Открыть ссылку и перейти","Копировать ссылку","Поделиться ссылкой"}:
            new String[]{"Копировать изображение","Скачать изображение","Копировать адрес изображения","Открыть изображение в новой вкладке"};
        dialogBuilder().setTitle("Изображение").setView(preview).setItems(actions,(d,i)->{
            if(destroyed||source!=current())return;
            switch(i){
                case 0:imageAction(source,image,false);break;
                case 1:imageAction(source,image,true);break;
                case 2:copyLink(image);break;
                case 3:openBackground(image);break;
                case 4:if(linked)openBackground(link);break;
                case 5:if(linked)apply(command("open_link",0,link),true);break;
                case 6:if(linked)copyLink(link);break;
                case 7:if(linked)shareLink(link);break;
            }
        }).setNegativeButton("Отмена",null).show();
    }
    private boolean longPressLink(WebView source){
        if(source!=current()||destroyed)return false;
        WebView.HitTestResult hit=source.getHitTestResult();if(hit==null)return false;
        int type=hit.getType();
        if(type==WebView.HitTestResult.SRC_ANCHOR_TYPE&&allowed(hit.getExtra())){
            linkMenu(source,hit.getExtra());return true;
        }
        if(type==WebView.HitTestResult.IMAGE_TYPE){
            String image=hit.getExtra();
            if(allowed(image)){imageMenu(source,image,null);return true;}
            return false;
        }
        if(type==WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE||type==WebView.HitTestResult.SRC_ANCHOR_TYPE){
            final String original=source.getUrl();
            final boolean linkedImage=type==WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE;
            Handler answer=new Handler(Looper.getMainLooper(),msg->{
                if(destroyed||source!=current()||!Objects.equals(original,source.getUrl()))return true;
                String url=msg.getData().getString("url");
                String image=msg.getData().getString("src");
                if(linkedImage&&allowed(image))imageMenu(source,image,url);
                else if(allowed(url))linkMenu(source,url);
                return true;
            });
            source.requestFocusNodeHref(Message.obtain(answer,1));return true;
        }
        // Leave ordinary selection and text input to WebView.
        return false;
    }
    private void buildFindPanel(LinearLayout root){
        findPanel=new LinearLayout(uiContext());findPanel.setGravity(Gravity.CENTER_VERTICAL);findPanel.setPadding(dp(8),0,dp(4),0);
        findInput=new EditText(uiContext());findInput.setId(0x1020108);findInput.setSingleLine(true);findInput.setTextSize(15);findInput.setHint("Найти на странице");findInput.setTextColor(INK);findInput.setBackground(shape(FIELD,14));findInput.setPadding(dp(10),0,dp(6),0);
        findInput.setImeOptions(EditorInfo.IME_ACTION_SEARCH|EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        findStatus=label("",12,MUTED);findStatus.setId(0x1020109);findStatus.setGravity(Gravity.CENTER);
        findPanel.addView(findInput,new LinearLayout.LayoutParams(0,dp(44),1));
        findPanel.addView(findStatus,new LinearLayout.LayoutParams(dp(54),dp(44)));
        findPanel.addView(icon("up","Предыдущее совпадение",()->{if(findTarget!=null)findTarget.findNext(false);}),new LinearLayout.LayoutParams(dp(44),dp(48)));
        findPanel.addView(icon("down","Следующее совпадение",()->{if(findTarget!=null)findTarget.findNext(true);}),new LinearLayout.LayoutParams(dp(44),dp(48)));
        ChromeButton close=icon("close","Закрыть поиск",()->closeFind(true));close.setId(0x102010a);
        findPanel.addView(close,new LinearLayout.LayoutParams(dp(44),dp(48)));
        findInput.addTextChangedListener(new TextWatcher(){
            public void beforeTextChanged(CharSequence s,int start,int count,int after){}
            public void onTextChanged(CharSequence s,int start,int before,int count){
                if(pendingFind!=null)uiHandler.removeCallbacks(pendingFind);
                String query=s.toString();WebView target=findTarget;
                if(target==null)return;
                findStatus.setText("");
                pendingFind=()->{pendingFind=null;if(findTarget!=target)return;if(query.isEmpty()){target.clearMatches();findStatus.setText("");}else target.findAllAsync(query);};
                uiHandler.postDelayed(pendingFind,180);
            }
            public void afterTextChanged(Editable s){}
        });
        findInput.setOnEditorActionListener((v,a,event)->{if(a==EditorInfo.IME_ACTION_SEARCH){((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(findInput.getWindowToken(),0);if(findTarget!=null)findTarget.requestFocus();return true;}return false;});
        findPanel.setVisibility(View.GONE);root.addView(findPanel,new LinearLayout.LayoutParams(-1,dp(50)));
    }
    private void openFind(){
        WebView w=current();if(w==null)return;
        if(findPanel==null)buildFindPanel(chromeLayer);
        if(findTarget==w){findInput.requestFocus();((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).showSoftInput(findInput,InputMethodManager.SHOW_IMPLICIT);return;}
        closeFind(false);findTarget=w;
        w.setFindListener((ordinal,count,done)->{if(findTarget==w&&done)findStatus.setText(findInput.length()==0?"":(count==0?"0":(ordinal+1)+"/"+count));});
        findPanel.setVisibility(View.VISIBLE);chromeHidden=false;settleChrome();findInput.requestFocus();
        findInput.post(()->{if(findTarget==w)((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).showSoftInput(findInput,InputMethodManager.SHOW_IMPLICIT);});
    }
    private void closeFind(boolean focusPage){
        if(pendingFind!=null){uiHandler.removeCallbacks(pendingFind);pendingFind=null;}
        if(findTarget==null)return;
        WebView old=findTarget;findTarget=null;old.setFindListener(null);old.clearMatches();
        ((InputMethodManager)getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(findInput.getWindowToken(),0);
        findInput.setText("");findStatus.setText("");findPanel.setVisibility(View.GONE);settleChrome();
        if(focusPage&&current()!=null)current().requestFocus();
    }
    private void performanceSettings(){
        dialogBuilder().setTitle("Производительность")
            .setSingleChoiceItems(new String[]{"Быстрый режим — сохранять загруженные вкладки","Экономия памяти — только активная вкладка","Скорость — сохранять вкладки и недавние страницы"},speedMode?2:memorySaver?1:0,(d,i)->{
                d.dismiss();
                if(i==1&&!memorySaver){
                    dialogBuilder().setTitle("Экономия памяти")
                        .setMessage("Фоновые вкладки будут выгружены. Их адреса сохранятся, но история переходов, незаполненные формы и воспроизведение могут быть потеряны.")
                        .setNegativeButton("Отмена",null).setPositiveButton("Включить",(x,j)->setPerformanceMode(1)).show();
                }else if(i==2&&!speedMode){
                    dialogBuilder().setTitle("Скорость")
                        .setMessage("Общий лимит живых страниц автоматически меняется по доступной памяти. Сейчас: "+liveBudget+" (включая активную и фоновые вкладки). Сохранённые документы открываются без перезагрузки. Новые ссылки внутри одного сайта используют текущий WebView для ускорения; возврат зависит от истории Chromium. Расход ОЗУ может вырасти; при нехватке памяти старые страницы выгружаются.")
                        .setNegativeButton("Отмена",null).setPositiveButton("Включить",(x,j)->setPerformanceMode(2)).show();
                }else setPerformanceMode(i);
            }).setNegativeButton("Отмена",null).show();
    }
    private void setPerformanceMode(int mode){
        memorySaver=mode==1;speedMode=mode==2;
        if(!speedMode)evictParked(0);
        if(memorySaver){nativeRecent(2,"");for(WebView w:views.values())if(recentCacheViews.contains(w))normalCache(w);}
        for(WebView w:views.values())w.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_IMPORTANT,!speedMode);
        getPreferences(MODE_PRIVATE).edit().putInt("performance_mode",mode).putBoolean("memory_saver",memorySaver).apply();
        recoverySamples=0;liveBudget=desiredBudget();enforceMemoryBudget();scheduleMemorySample();updateNav();
    }
    private LiveHistory liveHistory(int id){return liveHistory.computeIfAbsent(id,key->new LiveHistory());}
    private boolean hasLive(boolean forward){
        LiveHistory h=liveHistory.get(active);
        return h!=null&&!(forward?h.forward:h.back).isEmpty();
    }
    private boolean sameDocument(String a,String b){
        if(a==null||b==null)return false;
        return Uri.parse(a).buildUpon().fragment(null).build().equals(Uri.parse(b).buildUpon().fragment(null).build());
    }
    private boolean canPark(WebView w){
        return w!=null&&allowed(w.getUrl());
    }
    private void disposePage(WebView w){
        cacheKeys.remove(w);pendingGet.remove(w);recentCacheViews.remove(w);loadingInBackground.remove(w);knownGet.remove(w);
        if(videoOwner==w)exitVideo();
        if(findTarget==w)closeFind(false);
        ((PageView)w).savePosition();((PageView)w).cancelPosition();
        content.removeView(w);w.stopLoading();w.destroy();
    }
    private void evictSlot(LivePage slot){
        parked.remove(slot);WebView w=slot.view;slot.view=null;if(w!=null)disposePage(w);
    }
    private void evictParked(int limit){
        while(parked.size()>limit)evictSlot(parked.iterator().next());
    }
    // Navigation history and the live document pool are independent. Discarding
    // a forward branch must not destroy a still-recent document.
    private void discardForward(LiveHistory h){h.forward.clear();}
    private void forgetHistory(int id){
        liveHistory.remove(id);
        for(LivePage page:new ArrayList<>(parked))if(page.tab==id)evictSlot(page);
    }
    private void pushSlot(ArrayDeque<LivePage> stack,LivePage slot){
        if(slot==null)return;
        stack.addLast(slot);
        if(stack.size()>120)stack.removeFirst();
        evictParked(speedMode?Math.max(0,liveBudget-1):0);
    }
    private LivePage detachCurrent(int id){
        WebView w=views.remove(id);tabRecency.remove(id);
        lastUrls.remove(id);lastTitles.remove(id);
        if(w==null)return expressView!=null&&id==active?new LivePage(id,EXPRESS,null):null;
        String url=w.getUrl();
        if(!allowed(url)){disposePage(w);return null;}
        LivePage slot=new LivePage(id,url,null);
        ((PageView)w).savePosition();
        if(speedMode&&liveBudget>1&&canPark(w)){
            configureNativeSlots(w,0);
            w.clearFocus();w.setId(View.NO_ID);w.onPause();w.setVisibility(View.INVISIBLE);
            slot.view=w;parked.add(slot);
        }else disposePage(w);
        return slot;
    }
    private WebView takeView(LivePage slot){
        parked.remove(slot);WebView w=slot.view;slot.view=null;
        if(w!=null&&!Objects.equals(slot.url,w.getUrl())){disposePage(w);return null;}
        return w;
    }
    private boolean hasParkedAddress(int id,String url){
        for(LivePage page:parked)if(page.tab==id&&page.view!=null&&url.equals(page.url))return true;
        return false;
    }
    private WebView takeRecent(int id,String url){
        // Search the entire per-tab live pool, including pages no longer on the
        // forward stack. Most recent first; never transfer a WebView across tab owners.
        ArrayList<LivePage> candidates=new ArrayList<>(parked);
        for(int i=candidates.size()-1;i>=0;i--){
            LivePage p=candidates.get(i);
            if(p.tab==id&&url.equals(p.url)&&p.view!=null){
                WebView w=takeView(p);if(w!=null)return w;
            }
        }
        return null;
    }
    private void installLive(int id,WebView w){
        views.put(id,w);touchTab(id);w.setId(0x1020103);w.setVisibility(View.VISIBLE);w.onResume();((PageView)w).resumePosition();
        String url=w.getUrl(),title=w.getTitle();
        if(allowed(url)&&nativeUpdateTab(id,0,url))lastUrls.put(id,url);
        if(title!=null&&nativeUpdateTab(id,1,title))lastTitles.put(id,title);
    }
    private boolean restoreLive(boolean forward){
        LiveHistory h=liveHistory.get(active);
        if(h==null)return false;
        ArrayDeque<LivePage> source=forward?h.forward:h.back,dest=forward?h.back:h.forward;
        if(source.isEmpty())return false;
        LivePage target=source.removeLast();
        exitVideo();closeFind(false);
        WebView restored=takeView(target);
        if(restored==null&&speedMode)restored=takeRecent(active,target.url);
        pushSlot(dest,detachCurrent(active));
        fromExpress.remove(active);
        if(EXPRESS.equals(target.url)){
            apply(command("express",0,""),false);
        }else{
            nativeUpdateTab(active,0,target.url);
            if(restored!=null)installLive(active,restored);
            apply(command("state",0,""),false);
        }
        fromExpress.remove(active);updateNav();
        if(current()!=null)current().requestFocus();
        return true;
    }
    private boolean startLiveNavigation(int id,String target,boolean wasExpress){
        LiveHistory old=liveHistory.get(id);WebView w=views.get(id);
        // Bounded Chromium BFCache replaces custom per-document WebViews when available.
        if(w!=null&&allowed(target)&&((PageView)w).nativeSlots>0){if(old!=null)discardForward(old);return false;}
        if(!speedMode||liveBudget<=1){
            if(old!=null)discardForward(old);
            return false;
        }
        if(w!=null&&(!canPark(w)||sameDocument(w.getUrl(),target))){
            if(old!=null&&!Objects.equals(w.getUrl(),target))discardForward(old);
            return false;
        }
        if(w==null&&!wasExpress)return false;
        if(wasExpress&&EXPRESS.equals(target))return false;
        LiveHistory h=liveHistory(id);
        WebView reused=takeRecent(id,target);
        discardForward(h);
        pushSlot(h.back,detachCurrent(id));
        fromExpress.remove(id);
        if(reused!=null)installLive(id,reused);
        return true;
    }
    private int performanceMode(){return memorySaver?1:speedMode?2:0;}
    private int desiredBudget(){
        int cap=nativeMemoryBudget(performanceMode(),memoryClass,lowRamDevice,availableMiB,thresholdMiB,appPssMiB,totalMiB,systemLowMemory);
        if(android.os.SystemClock.elapsedRealtime()<pressureUntil)cap=Math.min(cap,pressureCap);
        return Math.max(1,cap);
    }
    private void touchTab(int id){tabRecency.remove(id);tabRecency.add(id);}
    private int residentCount(){return views.size()+parked.size();}
    private void trimResidents(int cap){
        // Evict old hidden history first, then the least recently used background
        // tab. The selected WebView is never destroyed by memory policy.
        while(residentCount()>cap&&!parked.isEmpty())evictSlot(parked.iterator().next());
        while(residentCount()>cap){
            Integer victim=null;
            for(Integer id:tabRecency)if(id!=active&&views.containsKey(id)){victim=id;break;}
            if(victim==null)for(Integer id:views.keySet())if(id!=active){victim=id;break;}
            if(victim==null)break;
            releaseView(victim);
        }
    }
    private void configureNativeSlots(WebView w,int slots){
        if(nativeTurbo==null||w==null)return;
        PageView page=(PageView)w;
        if(page.nativeSlots==slots&&page.nativeConfigured)return;
        page.nativeConfigured=true;
        page.nativeSlots=nativeTurbo.configure(w,slots)?slots:0;
    }
    private void enforceMemoryBudget(){
        WebView foreground=current();
        int reserve=nativeHistorySlots(performanceMode(),liveBudget,nativeHistoryEnabled&&nativeTurbo!=null&&nativeTurbo.supportsBounded(),!activityStopped&&foreground!=null);
        for(WebView w:views.values())if(w!=foreground)configureNativeSlots(w,0);
        for(LivePage slot:parked)if(slot.view!=null)configureNativeSlots(slot.view,0);
        // Reserve slots before enabling the native cache. No second renderer budget.
        if(!speedMode)evictParked(0);
        trimResidents(Math.max(1,liveBudget-reserve));
        if(foreground!=null)configureNativeSlots(foreground,reserve);
        nativeHistoryReserved=foreground==null?0:((PageView)foreground).nativeSlots;
        trimResidents(Math.max(1,liveBudget-nativeHistoryReserved));
    }
    private void nativeTurboSettings(){
        String status=nativeTurbo==null?"Проверка после открытия сайта":nativeTurbo.supportsBounded()?"BFCache поддерживается":"Ограниченный BFCache недоступен: используется прежний механизм";
        LinearLayout panel=new LinearLayout(uiContext());panel.setOrientation(LinearLayout.VERTICAL);panel.setPadding(dp(20),dp(8),dp(20),dp(8));
        panel.addView(label(status+"\nКэш Chromium: "+nativeHistoryReserved+" зарезервированных мест",13,MUTED));
        CheckBox history=new CheckBox(uiContext());history.setText("Нативный Back-Forward Cache");history.setChecked(nativeHistoryEnabled);history.setTextColor(INK);panel.addView(history);
        CheckBox connect=new CheckBox(uiContext());connect.setText("Предварительное подключение при нажатии на ярлык");connect.setChecked(preconnectEnabled);connect.setTextColor(INK);panel.addView(connect);
        panel.addView(label("BFCache: только активная страница, до 1–2 документов на 60 секунд, внутри общего бюджета ОЗУ. Экономия памяти отключает кэш. Подключение только после касания ярлыка, без загрузки страницы и без запуска движка.",13,MUTED));
        history.setOnCheckedChangeListener((v,checked)->{nativeHistoryEnabled=checked;getPreferences(MODE_PRIVATE).edit().putBoolean("native_history",checked).apply();enforceMemoryBudget();});
        connect.setOnCheckedChangeListener((v,checked)->{preconnectEnabled=checked;getPreferences(MODE_PRIVATE).edit().putBoolean("native_preconnect",checked).apply();});
        dialogBuilder().setTitle("Native Turbo").setView(panel).setPositiveButton("Готово",null).show();
    }
    private void preconnectShortcut(String url){
        if(!preconnectEnabled||memorySaver||systemLowMemory||liveBudget<=1||activityStopped||nativeTurbo==null||!nativeTurbo.supportsPreconnect())return;
        WebView page=timerAnchor();if(page==null)return;
        String origin=nativeCacheOrigin(url);
        if(origin==null||!origin.startsWith("https://"))return;
        long now=android.os.SystemClock.elapsedRealtime();
        if(now-lastPreconnect<30000)return;
        if(nativeTurbo.preconnect(page,origin))lastPreconnect=now;
    }
    private void runMemoryTick(){
        memorySampleScheduled=false;
        if(!activityStopped&&!destroyed&&residentCount()>0)sampleMemory(null);
    }
    private void cancelMemorySample(){
        uiHandler.removeCallbacks(memoryTick);memorySampleScheduled=false;
    }
    private void scheduleMemorySample(){
        if(destroyed||activityStopped||residentCount()==0){cancelMemorySample();return;}
        if(!memorySampleRunning&&!memorySampleScheduled){
            memorySampleScheduled=true;
            uiHandler.postDelayed(memoryTick,availableMiB<0?2000:12000);
        }
    }
    private static int toMiB(long bytes){return (int)Math.min(Integer.MAX_VALUE,Math.max(0,bytes/(1024L*1024L)));}
    private void applyMemorySample(int available,int threshold,int pss,int total,boolean low){
        availableMiB=available;thresholdMiB=threshold;appPssMiB=pss;totalMiB=total;systemLowMemory=low;
        int target=desiredBudget();
        if(target<liveBudget){liveBudget=target;recoverySamples=0;}
        else if(target>liveBudget){
            // Two consecutive healthy samples before raising the cap; no eager reload.
            if(++recoverySamples>=2){liveBudget=Math.min(target,liveBudget+1);recoverySamples=0;}
        }else recoverySamples=0;
        enforceMemoryBudget();
    }
    private void sampleMemory(TextView diagnostics){
        if(destroyed)return;
        if(diagnostics!=null)diagnostics.setText(memoryDescription());
        if(memorySampleRunning||memoryManager==null)return;
        memorySampleRunning=true;
        cancelMemorySample();
        memoryWorker.execute(()->{
            ActivityManager.MemoryInfo info=new ActivityManager.MemoryInfo();
            int available=-1,threshold=0,total=0,pss=0;boolean low=false;
            try{
                memoryManager.getMemoryInfo(info);
                available=toMiB(info.availMem);threshold=toMiB(info.threshold);total=toMiB(info.totalMem);low=info.lowMemory;
                pss=(int)Math.min(Integer.MAX_VALUE,Math.max(0,android.os.Debug.getPss()/1024L));
            }catch(RuntimeException ignored){}
            final int a=available,t=threshold,p=pss,all=total;final boolean l=low;
            uiHandler.post(()->{
                memorySampleRunning=false;
                if(destroyed)return;
                applyMemorySample(a,t,p,all,l);
                if(diagnostics!=null&&diagnostics.isAttachedToWindow())diagnostics.setText(memoryDescription());
                scheduleMemorySample();
            });
        });
    }
    private String memoryDescription(){
        return "Процесс Rusty (PSS): "+(availableMiB<0?"—":appPssMiB+" МиБ")
            +"\nСвободная память системы: "+(availableMiB<0?"—":availableMiB+" / "+totalMiB+" МиБ")
            +"\nЖивых WebView: "+residentCount()+" / "+liveBudget
            +"\nФоновые вкладки: "+(views.size()-(current()==null?0:1))
            +"\nСохранённые документы: "+parked.size()+"\nBFCache: "+nativeHistoryReserved+" зарезервированных мест"
            +"\n\nPSS относится к основному процессу. Изолированные процессы Chromium не входят в этот показатель; свободная память системы учитывает их косвенно.";
    }
    private void memorySettings(){
        TextView stats=label(memoryDescription(),15,INK);stats.setPadding(dp(20),dp(12),dp(20),dp(12));
        AlertDialog dialog=dialogBuilder().setTitle("Оперативная память").setView(stats)
            .setNeutralButton("Обновить",null).setPositiveButton("Закрыть",null).create();
        dialog.show();dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener(v->sampleMemory(stats));
        sampleMemory(stats);
    }
    private WebView timerAnchor(){
        WebView w=current();return w!=null?w:views.isEmpty()?null:views.values().iterator().next();
    }
    private void suspendTimers(){
        WebView w=timerAnchor();
        if(batterySaver&&activityStopped&&!timersSuspended&&w!=null){
            w.pauseTimers();timersSuspended=true;
        }
    }
    private void resumeTimers(){
        WebView w=timerAnchor();
        if(timersSuspended&&w!=null){w.resumeTimers();timersSuspended=false;}
    }
    private void setBatterySaver(boolean enabled){
        batterySaver=enabled;getPreferences(MODE_PRIVATE).edit().putBoolean("battery_saver",enabled).apply();
        if(enabled)suspendTimers();else resumeTimers();
    }
    private void applyImagePolicy(WebSettings settings){
        // Block both network and embedded image resources in the explicit no-images
        // mode. Blocking only network images allows inline placeholders to flash
        // before a site replaces their src with a blocked remote URL.
        if(lightLoading){
            settings.setBlockNetworkImage(true);
            settings.setLoadsImagesAutomatically(false);
        }else{
            settings.setLoadsImagesAutomatically(true);
            settings.setBlockNetworkImage(false);
        }
    }
    private void setLightLoading(boolean enabled){
        if(lightLoading==enabled)return;
        lightLoading=enabled;getPreferences(MODE_PRIVATE).edit().putBoolean("light_loading",enabled).apply();
        for(WebView w:views.values())applyImagePolicy(w.getSettings());
        for(LivePage p:parked)if(p.view!=null)applyImagePolicy(p.view.getSettings());
        Toast.makeText(this,enabled?"Режим без изображений: действует на следующие загрузки":"Загрузка изображений включена",Toast.LENGTH_SHORT).show();
    }
    private static void flushCookiesAsync(){
        if(!cookieFlushQueued.compareAndSet(false,true))return;
        try{
            cookieWorker.execute(()->{
                cookieFlushQueued.set(false);
                try{CookieManager.getInstance().flush();}
                catch(RuntimeException e){android.util.Log.w("Rowser","Cookie flush failed",e);}
            });
        }catch(java.util.concurrent.RejectedExecutionException e){cookieFlushQueued.set(false);}
    }
    private void energySettings(){
        LinearLayout options=new LinearLayout(uiContext());options.setOrientation(LinearLayout.VERTICAL);
        options.setPadding(dp(20),dp(8),dp(20),dp(8));
        CheckBox battery=new CheckBox(uiContext());battery.setText("Экономия аккумулятора в фоне");battery.setChecked(batterySaver);
        battery.setTextColor(INK);battery.setMinHeight(dp(48));options.addView(battery,new LinearLayout.LayoutParams(-1,-2));
        CheckBox images=new CheckBox(uiContext());images.setText("Без изображений (экономия трафика)");images.setChecked(lightLoading);
        images.setTextColor(INK);images.setMinHeight(dp(48));options.addView(images,new LinearLayout.LayoutParams(-1,-2));
        TextView note=label("В этом режиме не загружаются обычные картинки и встроенные миниатюры. Вернуть их можно через меню «Показать изображения».",13,MUTED);
        note.setPadding(dp(8),dp(4),dp(8),dp(8));options.addView(note);
        ScrollView scroll=new ScrollView(uiContext());scroll.setFillViewport(false);scroll.addView(options);
        dialogBuilder().setTitle("Аккумулятор и загрузка")
            .setView(scroll)
            .setPositiveButton("Применить",(d,i)->{
                final boolean[] choices={battery.isChecked(),images.isChecked()};
                if(choices[0]&&!batterySaver){
                    dialogBuilder().setTitle("Экономия аккумулятора")
                        .setMessage("При сворачивании браузера таймеры всех сайтов будут приостановлены. Фоновые веб-приложения и воспроизведение могут работать иначе. При возвращении таймеры возобновятся.")
                        .setNegativeButton("Отмена",null).setPositiveButton("Включить",(x,j)->{setBatterySaver(true);setLightLoading(choices[1]);}).show();
                }else{setBatterySaver(choices[0]);setLightLoading(choices[1]);}
            }).setNegativeButton("Отмена",null).show();
    }
    private void saveHome(String url){
        if(!EXPRESS.equals(url)&&!allowed(url)){Toast.makeText(this,"Введите полный HTTP(S)-адрес",Toast.LENGTH_SHORT).show();return;}
        if(!command("home_setting",0,url).isNull("error"))return;
        homeUrl=url;getPreferences(MODE_PRIVATE).edit().putString("home_url",url).apply();
        Toast.makeText(this,"Стартовая страница сохранена",Toast.LENGTH_SHORT).show();
    }
    private void customHome(){
        EditText input=new EditText(uiContext());input.setSingleLine(true);input.setInputType(android.text.InputType.TYPE_CLASS_TEXT|android.text.InputType.TYPE_TEXT_VARIATION_URI);
        input.setText(homeUrl);input.selectAll();
        LinearLayout wrap=new LinearLayout(uiContext());wrap.setPadding(dp(20),dp(8),dp(20),0);wrap.addView(input,new LinearLayout.LayoutParams(-1,-2));
        AlertDialog dialog=dialogBuilder().setTitle("Свой адрес").setView(wrap)
            .setPositiveButton("Сохранить",null).setNegativeButton("Отмена",null).create();
        dialog.show();dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
            String value=input.getText().toString().trim();
            if(!value.contains("://")&&!value.isEmpty())value="https://"+value;
            if(!allowed(value)){input.setError("Неверный HTTP(S)-адрес");return;}
            saveHome(value);dialog.dismiss();
        });
    }
    private void homeSettings(){
        String[] names={"Google","Яндекс","DuckDuckGo","YouTube","Экспресс-панель","Текущая страница","Свой адрес"};
        String[] urls={DEFAULT_HOME,"https://ya.ru/","https://duckduckgo.com/","https://www.youtube.com/",EXPRESS};
        dialogBuilder().setTitle("Стартовая страница").setItems(names,(d,i)->{
            if(i<urls.length)saveHome(urls[i]);else if(i==5)saveHome(addressUrl);else customHome();
        }).setNegativeButton("Отмена",null).show();
    }
    private void searchSettings(){
        dialogBuilder().setTitle("Поисковик по умолчанию")
            .setSingleChoiceItems(SEARCH_NAMES,searchEngine,(d,i)->{
                if(command("search_setting",i,webOnly?"web":"normal").isNull("error")){
                    searchEngine=i;getPreferences(MODE_PRIVATE).edit().putInt("search_engine",i).apply();if(expressView!=null){removeExpress();showExpress();}
                }d.dismiss();
            }).setNegativeButton("Отмена",null).show();
    }
    private void startupSettings(){
        dialogBuilder().setTitle("При запуске")
            .setSingleChoiceItems(new String[]{"Последняя вкладка и восстановление сессии","Выбранная стартовая страница","Экспресс-панель"},startupMode,(d,i)->{
                startupMode=i;getPreferences(MODE_PRIVATE).edit().putInt("startup_mode",i).apply();d.dismiss();
            }).setNegativeButton("Отмена",null).show();
    }
    private void sessionSettings(){
        dialogBuilder().setTitle("Вкладки и быстрый доступ")
            .setSingleChoiceItems(new String[]{"Не переключаться на открытые вкладки","Повторно использовать открытые вкладки"},reuseTabs?1:0,(d,i)->{
                reuseTabs=i==1;getPreferences(MODE_PRIVATE).edit().putBoolean("reuse_tabs",reuseTabs).apply();d.dismiss();
            }).setNegativeButton("Отмена",null).show();
    }
    private void loadAdExceptions(){
        HashSet<String> origins=new HashSet<>();
        for(String origin:getPreferences(MODE_PRIVATE).getStringSet("ad_exceptions",Collections.emptySet())){
            if(origins.size()>=AD_EXCEPTION_LIMIT)break;
            if(origin!=null&&origin.equals(nativeCacheOrigin(origin)))origins.add(origin);
        }
        adExceptions=Collections.unmodifiableSet(origins);
    }
    private boolean adException(String url){
        String origin=nativeCacheOrigin(url==null?"":url);
        return origin!=null&&adExceptions.contains(origin);
    }
    private void refreshAdPolicy(){
        // Previously cached documents may have loaded under different rules.
        // Do not automatically reload a page (it may contain a submitted form).
        evictParked(0);
        for(WebView page:views.values())configureNativeSlots(page,0);
        nativeHistoryReserved=0;
        WebView page=current();if(page!=null)applyCosmeticAds(page);
        enforceMemoryBudget();
    }
    private void setAdMode(int mode){
        adMode=Math.max(0,Math.min(2,mode));
        getPreferences(MODE_PRIVATE).edit().putInt("ad_mode",adMode).putBoolean("ad_block",adMode!=0).apply();
        refreshAdPolicy();
    }
    private void setCosmeticAds(boolean enabled){
        cosmeticAds=enabled;getPreferences(MODE_PRIVATE).edit().putBoolean("ad_cosmetic",enabled).apply();
        refreshAdPolicy();
    }
    private void setAdException(String url,boolean disabled){
        String origin=nativeCacheOrigin(url==null?"":url);if(origin==null)return;
        HashSet<String> next=new HashSet<>(adExceptions);
        if(disabled){
            if(!next.contains(origin)&&next.size()>=AD_EXCEPTION_LIMIT){Toast.makeText(this,"Лимит исключений: 64 сайта",Toast.LENGTH_SHORT).show();return;}
            next.add(origin);
        }else next.remove(origin);
        adExceptions=Collections.unmodifiableSet(next);
        getPreferences(MODE_PRIVATE).edit().putStringSet("ad_exceptions",next).apply();
        refreshAdPolicy();
    }
    private void toggleAdException(){
        if(!allowed(addressUrl))return;
        boolean disabled=!adException(addressUrl);
        setAdException(addressUrl,disabled);
        Toast.makeText(this,adException(addressUrl)?"Фильтр отключён для сайта. Обновите страницу вручную.":"Фильтр включён для сайта. Обновите страницу вручную.",Toast.LENGTH_LONG).show();
    }
    private void adExceptionsSettings(){
        ArrayList<String> origins=new ArrayList<>(adExceptions);Collections.sort(origins);
        if(origins.isEmpty()){dialogBuilder().setTitle("Исключения AdBlock").setMessage("Список пуст. Отключить фильтр для текущего сайта можно через действия со страницей.").setPositiveButton("OK",null).show();return;}
        dialogBuilder().setTitle("Исключения · нажмите для удаления").setItems(origins.toArray(new String[0]),(d,i)->setAdException(origins.get(i),false)).setNegativeButton("Закрыть",null).show();
    }
    private void adSettings(){
        LinearLayout panel=new LinearLayout(uiContext());panel.setOrientation(LinearLayout.VERTICAL);panel.setPadding(dp(20),dp(8),dp(20),dp(8));
        panel.addView(label("Заблокировано за сеанс: реклама "+blockedAds.get()+" · трекеры "+blockedTrackers.get(),14,INK));
        RadioGroup modes=new RadioGroup(uiContext());modes.setOrientation(RadioGroup.VERTICAL);
        String[] names={"Выключено","Обычный — реклама","Строгий — реклама и трекеры"};
        for(int i=0;i<names.length;i++){RadioButton choice=new RadioButton(uiContext());choice.setId(100+i);choice.setText(names[i]);choice.setTextColor(INK);modes.addView(choice);}
        modes.check(100+adMode);modes.setOnCheckedChangeListener((group,id)->setAdMode(id-100));panel.addView(modes);
        CheckBox cosmetic=new CheckBox(uiContext());cosmetic.setText("Скрывать известные рекламные блоки");cosmetic.setTextColor(INK);cosmetic.setChecked(cosmeticAds);cosmetic.setOnCheckedChangeListener((v,checked)->setCosmeticAds(checked));panel.addView(cosmetic);
        String url=addressUrl;
        if(allowed(url)){
            CheckBox exception=new CheckBox(uiContext());exception.setText("Не блокировать на текущем сайте");exception.setTextColor(INK);exception.setChecked(adException(url));
            exception.setOnCheckedChangeListener((v,checked)->{setAdException(url,checked);if(exception.isChecked()!=adException(url))exception.setChecked(adException(url));});panel.addView(exception);
        }
        Button exceptions=new Button(uiContext());exceptions.setText("Исключения ("+adExceptions.size()+")");exceptions.setOnClickListener(v->adExceptionsSettings());panel.addView(exceptions);
        panel.addView(label("Фильтр не блокирует открытие основных страниц. Строгий режим может нарушать работу отдельных сайтов. Изменения действуют для новых запросов; при необходимости обновите страницу вручную. Видеореклама и реклама с неизвестных адресов могут остаться.",13,MUTED));
        ScrollView scroll=new ScrollView(uiContext());scroll.addView(panel);
        dialogBuilder().setTitle("AdBlock 2.0").setView(scroll).setPositiveButton("Готово",null).show();
    }
    private void applyCosmeticAds(WebView w){
        if(w==null||destroyed)return;
        PageView page=(PageView)w;
        boolean hide=adMode!=0&&cosmeticAds&&!page.adOrigin.isEmpty()&&!adExceptions.contains(page.adOrigin);
        // Only a fixed set of recognizable ad slots, no generic class matching,
        // script bridge, polling or mutation observer.
        if(!hide&&!page.cosmeticApplied)return;
        page.cosmeticApplied=hide;
        String script=hide?"(function(){if(document.getElementById('__rusty_adblock_style'))return;var s=document.createElement('style');s.id='__rusty_adblock_style';s.textContent='ins.adsbygoogle,div[id^=\"google_ads_iframe_\"]{display:none!important}';(document.head||document.documentElement).appendChild(s);})()"
            :"(function(){var s=document.getElementById('__rusty_adblock_style');if(s)s.remove();})()";
        w.evaluateJavascript(script,null);
    }
    private void quickSettings(){
        if(quickSites.isEmpty()){dialogBuilder().setTitle("Быстрое открытие").setMessage("Включите ⚡ через меню сайта или долгим нажатием на ярлык.").setPositiveButton("OK",null).show();return;}
        String[] urls=quickSites.toArray(new String[0]);
        dialogBuilder().setTitle("Быстрое открытие · отключить страницу").setItems(urls,(d,i)->toggleQuick(urls[i])).setNegativeButton("Закрыть",null).show();
    }
    private void clearHttpCache(){
        nativeRecent(2,"");evictParked(0);
        for(WebView page:views.values()){configureNativeSlots(page,0);normalCache(page);}
        nativeHistoryReserved=0;
        WebView page=timerAnchor();
        if(page!=null){page.clearCache(true);enforceMemoryBudget();return;}
        // Explicit cache clearing from the native start page may initialize WebView.
        ensureWebEngine();WebView temporary=new WebView(this);
        try{temporary.clearCache(true);}finally{temporary.destroy();}
    }
    private void cacheSettings(){
        dialogBuilder().setTitle("Кэш и данные сайтов")
            .setMessage("HTTP-кэш Chromium автоматически сохраняет ресурсы на диске и соблюдает правила HTTP. При повторном явном открытии недавних GET-адресов действует приоритет кэша до 90 секунд, если не выбран режим HTTP для сайта. Настройте исключения в разделе «Кэш отдельных сайтов». Явно отмеченные ⚡ страницы имеют отдельный приоритет, даже в режиме экономии памяти. Ручное обновление всегда возвращает стандартные правила HTTP. Очистка кэша освобождает сохранённые живые документы. Кэш не гарантирует офлайн-доступ.")
            .setPositiveButton("Закрыть",null)
            .setNeutralButton("Очистить кэш",(d,i)->dialogBuilder().setMessage("Очистить HTTP-кэш? Cookies и история сохранятся.").setNegativeButton("Отмена",null).setPositiveButton("Очистить",(x,j)->{clearHttpCache();}).show())
            .setNegativeButton("Cookies и кэш",(d,i)->clearSiteData()).show();
    }
    private void clearSiteData(){
        dialogBuilder().setMessage("Удалить cookies всех вкладок и HTTP-кэш?").setNegativeButton("Отмена",null)
            .setPositiveButton("Удалить",(x,y)->{ensureWebEngine();CookieManager.getInstance().removeAllCookies(done->flushCookiesAsync());clearHttpCache();}).show();
    }
    private static final String[] CATEGORY_NAMES={"Внешний вид","Навигация","Главная и поиск","Производительность","Кэш и данные","Конфиденциальность","Диагностика","О браузере"};
    private static final String[] CATEGORY_DETAILS={"Темы браузера и сайтов","Адресная строка, вкладки","Старт, запуск, поисковик","Скорость, память, аккумулятор","Правила сайтов и быстрое открытие","Реклама, cookies и кэш","ОЗУ и время загрузки","Версия и обновления"};
    private static final int[][] CATEGORY_ITEMS={{15,16},{3,4,17,18},{0,1,2,9},{6,7,19},{10,13},{5,8},{12,14},{11}};
    private String settingName(int id){
        String[] names={"Стартовая страница","Поисковик по умолчанию","При запуске","Вкладки и быстрый доступ","Адресная строка","Блокировка рекламы","Производительность","Аккумулятор и загрузка","Кэш и данные сайтов",webOnly?"Google: обычный поиск":"Google: режим Веб","Быстрое открытие","О браузере","Оперативная память","Кэш отдельных сайтов","Диагностика загрузки","Тема оформления","Оформление сайтов","Расположение адресной строки","Нижняя панель вкладок","Native Turbo"};
        return names[id];
    }
    private void openSetting(int id){
        switch(id){
            case 0:homeSettings();break;case 1:searchSettings();break;case 2:startupSettings();break;
            case 3:sessionSettings();break;case 4:panelSettings();break;case 5:adSettings();break;
            case 6:performanceSettings();break;case 7:energySettings();break;case 8:cacheSettings();break;
            case 9:webOnly=!webOnly;command("search_setting",searchEngine,webOnly?"web":"normal");getPreferences(MODE_PRIVATE).edit().putBoolean("web_only",webOnly).apply();Toast.makeText(this,webOnly?"Google Веб: следующие запросы":"Google: обычный поиск",Toast.LENGTH_SHORT).show();break;
            case 10:quickSettings();break;
            case 11:dialogBuilder().setTitle("Rusty 0.56").setMessage("Rust + Android System WebView (Chromium).").setPositiveButton("OK",null).show();break;
            case 12:memorySettings();break;case 13:siteCacheList();break;case 14:loadingDiagnostics();break;
            case 15:themeSettings();break;case 16:webThemeSettings();break;
            case 17:addressPlacementSettings();break;case 18:compactTabsSettings();break;case 19:nativeTurboSettings();break;
        }
    }
    private void closeSettings(){
        AlertDialog child=settingsCategory,parent=settingsRoot;
        settingsCategory=null;settingsRoot=null;settingsCategoryIndex=-1;settingsSearch=null;
        if(child!=null)child.dismiss();if(parent!=null)parent.dismiss();
    }
    private void refreshSettingsTheme(){
        if(settingsRoot==null||!settingsRoot.isShowing())return;
        int category=settingsCategoryIndex;String query=settingsSearch==null?"":settingsSearch.getText().toString();
        closeSettings();settings();
        if(settingsSearch!=null)settingsSearch.setText(query);
        if(category>=0)openCategory(category);
    }
    private void openCategory(int category){
        int[] ids=CATEGORY_ITEMS[category];String[] labels=new String[ids.length];
        for(int i=0;i<ids.length;i++)labels[i]=settingName(ids[i]);
        AlertDialog dialog=dialogBuilder().setTitle("Раздел · "+CATEGORY_NAMES[category]).setItems(labels,null)
            .setNeutralButton("К категориям",null).setNegativeButton("Закрыть",(d,i)->closeSettings()).create();
        settingsCategory=dialog;settingsCategoryIndex=category;
        dialog.setOnDismissListener(d->{if(settingsCategory==dialog){settingsCategory=null;settingsCategoryIndex=-1;}});
        dialog.show();dialog.getListView().setOnItemClickListener((parent,view,position,id)->openSetting(ids[position]));
    }
    private void settingsRow(LinearLayout rows,String title,String subtitle,Runnable action){
        LinearLayout row=new LinearLayout(uiContext());row.setGravity(Gravity.CENTER_VERTICAL);row.setPadding(dp(16),dp(10),dp(12),dp(10));row.setMinimumHeight(dp(62));row.setBackground(ripple(Color.TRANSPARENT,12));
        LinearLayout words=new LinearLayout(uiContext());words.setOrientation(LinearLayout.VERTICAL);
        TextView name=label(title,16,INK);words.addView(name);
        if(subtitle!=null)words.addView(label(subtitle,12,MUTED));
        row.addView(words,new LinearLayout.LayoutParams(0,-2,1));TextView arrow=label("›",24,MUTED);row.addView(arrow);
        row.setOnClickListener(v->action.run());rows.addView(row,new LinearLayout.LayoutParams(-1,-2));
    }
    private void settings(){
        if(settingsRoot!=null&&settingsRoot.isShowing())return;
        LinearLayout panel=new LinearLayout(uiContext());panel.setOrientation(LinearLayout.VERTICAL);panel.setPadding(dp(8),dp(4),dp(8),dp(4));
        EditText search=new EditText(uiContext());search.setSingleLine(true);search.setTextColor(INK);search.setHintTextColor(MUTED);search.setHint("Поиск по настройкам");search.setTextSize(15);search.setPadding(dp(14),0,dp(14),0);search.setBackground(shape(FIELD,16));
        LinearLayout.LayoutParams inputParams=new LinearLayout.LayoutParams(-1,dp(48));inputParams.setMargins(dp(8),dp(4),dp(8),dp(6));panel.addView(search,inputParams);
        ScrollView scroll=new ScrollView(uiContext());LinearLayout rows=new LinearLayout(uiContext());rows.setOrientation(LinearLayout.VERTICAL);scroll.addView(rows);panel.addView(scroll,new LinearLayout.LayoutParams(-1,Math.min(dp(500),getResources().getDisplayMetrics().heightPixels/2)));
        AlertDialog dialog=dialogBuilder().setTitle("Настройки").setView(panel).setNegativeButton("Закрыть",(d,i)->closeSettings()).create();
        settingsRoot=dialog;settingsSearch=search;
        dialog.setOnDismissListener(d->{if(settingsRoot==dialog){settingsRoot=null;settingsSearch=null;}});
        Runnable rebuild=()->{
            rows.removeAllViews();String query=search.getText().toString().trim().toLowerCase(Locale.ROOT);
            if(query.isEmpty()){
                for(int i=0;i<CATEGORY_NAMES.length;i++){final int category=i;settingsRow(rows,CATEGORY_NAMES[i],CATEGORY_DETAILS[i],()->{((InputMethodManager)getSystemService(INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(search.getWindowToken(),0);search.clearFocus();openCategory(category);});}
            }else{
                for(int c=0;c<CATEGORY_ITEMS.length;c++)for(int id:CATEGORY_ITEMS[c]){
                    String name=settingName(id);
                    if(name.toLowerCase(Locale.ROOT).contains(query)||CATEGORY_NAMES[c].toLowerCase(Locale.ROOT).contains(query)){
                        final int choice=id;settingsRow(rows,name,CATEGORY_NAMES[c],()->{((InputMethodManager)getSystemService(INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(search.getWindowToken(),0);search.clearFocus();openSetting(choice);});
                    }
                }
                if(rows.getChildCount()==0)settingsRow(rows,"Ничего не найдено",null,()->search.setText(""));
            }
            scroll.scrollTo(0,0);
        };
        search.addTextChangedListener(new TextWatcher(){
            public void beforeTextChanged(CharSequence s,int start,int count,int after){}
            public void onTextChanged(CharSequence s,int start,int before,int count){rebuild.run();}
            public void afterTextChanged(Editable s){}
        });
        rebuild.run();panel.setFocusableInTouchMode(true);panel.requestFocus();dialog.show();
        if(dialog.getWindow()!=null)dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN|WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
    }
    private void menuAction(int id){
        if(destroyed||isFinishing())return;
        switch(id){
            case 1:if(current()!=null&&current().canGoForward())navigateNativeHistory(current(),1);else restoreLive(true);break;
            case 2:apply(command(reuseTabs?"home_reuse":"home",active,""),true);break;
            case 24:navigateBack();break;case 3:apply(command("new",0,""),true);break;
            case 4:copyLink(addressUrl);break;case 8:pasteAndGo();break;case 9:shareLink(addressUrl);break;
            case 10:openFind();break;case 11:apply(command("reopen",0,""),true);break;case 12:toggleBookmark();break;
            case 13:showLibrary(true);break;case 14:showLibrary(false);break;case 15:showDownloads();break;
            case 19:setLightLoading(false);break;case 20:settings();break;case 21:apply(command("express",0,""),true);break;
            case 22:editShortcut(-1);break;case 23:toggleQuick(addressUrl);break;
            case 25:if(current()!=null)reloadFresh(current());break;case 26:themeSettings();break;case 27:showTabs();break;
            case 28:pageActions();break;case 29:toggleAdException();break;
        }
    }
    private void menuSelect(Dialog dialog,int id){dialog.dismiss();uiHandler.post(()->menuAction(id));}
    private void menuGridRow(LinearLayout panel,Dialog dialog,String[] titles,String[] symbols,int[] ids,boolean[] enabled){
        LinearLayout row=new LinearLayout(uiContext());row.setGravity(Gravity.CENTER);
        for(int i=0;i<ids.length;i++){
            final int id=ids[i];LinearLayout cell=new LinearLayout(uiContext());cell.setOrientation(LinearLayout.VERTICAL);cell.setGravity(Gravity.CENTER);cell.setMinimumHeight(dp(76));cell.setPadding(dp(3),dp(6),dp(3),dp(6));cell.setBackground(ripple(FIELD,14));
            TextView mark=label(symbols[i],23,enabled[i]?ACCENT:MUTED);mark.setGravity(Gravity.CENTER);cell.addView(mark);
            TextView title=label(titles[i],12,enabled[i]?INK:MUTED);title.setGravity(Gravity.CENTER);title.setMaxLines(2);cell.addView(title);
            cell.setEnabled(enabled[i]);cell.setOnClickListener(v->menuSelect(dialog,id));
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,dp(84),1);lp.setMargins(dp(3),dp(3),dp(3),dp(3));row.addView(cell,lp);
        }
        panel.addView(row,new LinearLayout.LayoutParams(-1,-2));
    }
    private void menuRow(LinearLayout panel,Dialog dialog,String title,int id,boolean enabled){
        TextView row=label(title,16,enabled?INK:MUTED);row.setGravity(Gravity.CENTER_VERTICAL);row.setPadding(dp(16),0,dp(12),0);row.setMinimumHeight(dp(50));row.setBackground(ripple(Color.TRANSPARENT,12));
        row.setEnabled(enabled);row.setOnClickListener(v->menuSelect(dialog,id));panel.addView(row,new LinearLayout.LayoutParams(-1,-2));
    }
    private void pageActions(){
        ensureBookmarks();boolean site=allowed(addressUrl);WebView w=current();
        ArrayList<String> titles=new ArrayList<>();ArrayList<Integer> ids=new ArrayList<>();
        if(site){titles.add("Копировать адрес");ids.add(4);titles.add("Поделиться страницей");ids.add(9);titles.add(entryIndex(bookmarks,addressUrl)>=0?"Удалить из закладок":"Добавить в закладки");ids.add(12);}
        titles.add("Вставить и перейти");ids.add(8);
        if(w!=null){titles.add("Найти на странице");ids.add(10);}
        if(w!=null&&site){titles.add("Добавить на экспресс-панель");ids.add(22);titles.add(quickKey(addressUrl)==null?"⚡ Быстрое открытие":"⚡ Отключить быстрое открытие");ids.add(23);}
        if(site){titles.add(adException(addressUrl)?"Включить AdBlock для сайта":"Отключить AdBlock для сайта");ids.add(29);}
        if(lightLoading){titles.add("Показать изображения");ids.add(19);}
        dialogBuilder().setTitle("Действия со страницей").setItems(titles.toArray(new String[0]),(d,i)->menuAction(ids.get(i))).setNeutralButton("В меню",(d,i)->menu()).setNegativeButton("Закрыть",null).show();
    }
    private void menu(){
        WebView w=current();boolean back=(w!=null&&(w.canGoBack()||fromExpress.contains(active)))||hasLive(false);
        boolean forward=(w!=null&&w.canGoForward())||hasLive(true);
        Dialog dialog=new Dialog(uiContext());dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        LinearLayout sheet=new LinearLayout(uiContext());sheet.setOrientation(LinearLayout.VERTICAL);sheet.setPadding(dp(12),dp(8),dp(12),dp(12));sheet.setBackground(shape(PAPER,22));
        View handle=new View(uiContext());handle.setBackground(shape(MUTED,3));LinearLayout.LayoutParams hp=new LinearLayout.LayoutParams(dp(36),dp(4));hp.gravity=Gravity.CENTER;hp.setMargins(0,dp(4),0,dp(8));sheet.addView(handle,hp);
        ScrollView scroll=new ScrollView(uiContext());LinearLayout panel=new LinearLayout(uiContext());panel.setOrientation(LinearLayout.VERTICAL);scroll.addView(panel);sheet.addView(scroll,new LinearLayout.LayoutParams(-1,Math.min(dp(440),Math.round(getResources().getDisplayMetrics().heightPixels*0.68f))));
        menuGridRow(panel,dialog,new String[]{"Назад","Вперёд","Обновить","Главная"},new String[]{"←","→","↻","⌂"},new int[]{24,1,25,2},new boolean[]{back,forward,w!=null,true});
        menuGridRow(panel,dialog,new String[]{"Новая вкладка","Закладки","История","Загрузки"},new String[]{"+","☆","◷","↓"},new int[]{3,13,14,15},new boolean[]{shownCount<tabLimit,true,true,true});
        menuRow(panel,dialog,"Настройки",20,true);
        menuRow(panel,dialog,"Действия со страницей",28,true);
        menuRow(panel,dialog,"Тема оформления",26,true);
        menuRow(panel,dialog,"Вкладки",27,true);
        menuRow(panel,dialog,"Экспресс-панель",21,true);
        menuRow(panel,dialog,"Вернуть закрытую вкладку",11,shownCount<tabLimit&&command("state",0,"").optBoolean("can_reopen"));
        dialog.setContentView(sheet);dialog.setCanceledOnTouchOutside(true);dialog.show();
        Window window=dialog.getWindow();if(window!=null){window.setBackgroundDrawableResource(android.R.color.transparent);window.setGravity(Gravity.BOTTOM);window.setLayout(-1,-2);}
    }
    private void showTabs(){
        JSONObject state=command("state",0,"");
        JSONArray list=state.optJSONArray("tabs");if(list==null)return;
        LinearLayout rows=new LinearLayout(uiContext());rows.setOrientation(LinearLayout.VERTICAL);rows.setPadding(dp(16),dp(4),dp(16),dp(12));
        ScrollView scroll=new ScrollView(uiContext());scroll.addView(rows);scroll.setFillViewport(true);
        AlertDialog dialog=dialogBuilder().setTitle("Вкладки · "+list.length()).setView(scroll).setPositiveButton("Новая вкладка",(d,i)->apply(command("new",0,""),true)).setNegativeButton("Готово",null).create();
        for(int i=0;i<list.length();i++){
            JSONObject t=list.optJSONObject(i);if(t==null)continue;int id=t.optInt("id");
            LinearLayout row=new LinearLayout(uiContext());row.setGravity(Gravity.CENTER_VERTICAL);row.setBackground(ripple(id==active?SELECTED:FIELD,14));
            LinearLayout info=new LinearLayout(uiContext());info.setOrientation(LinearLayout.VERTICAL);info.setGravity(Gravity.CENTER_VERTICAL);info.setPadding(dp(14),dp(10),dp(8),dp(10));
            TextView title=label(t.optString("title","Вкладка"),15,INK);title.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));title.setMaxLines(2);title.setEllipsize(TextUtils.TruncateAt.END);
            String url=t.optString("url");String host=Uri.parse(url).getHost();
            TextView subtitle=label((id==active?"Активна · ":!views.containsKey(id)?"Не загружена · ":"")+(EXPRESS.equals(url)?"Локальная страница":host==null?url:host),12,MUTED);subtitle.setSingleLine(true);subtitle.setEllipsize(TextUtils.TruncateAt.END);
            info.addView(title);info.addView(subtitle);
            info.setContentDescription(title.getText()+" · "+subtitle.getText());
            info.setId(0x1020200+i);
            info.setOnClickListener(v->{dialog.dismiss();apply(command("select",id,""),false);});
            row.addView(info,new LinearLayout.LayoutParams(0,-2,1));
            ChromeButton close=icon("close","Закрыть вкладку",()->{dialog.dismiss();apply(command("close",id,""),false);showTabs();});
            close.setEnabled(list.length()>1);row.addView(close,new LinearLayout.LayoutParams(dp(48),dp(48)));
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(-1,-2);lp.setMargins(0,dp(4),0,dp(4));rows.addView(row,lp);
        }
        dialog.show();dialog.getButton(AlertDialog.BUTTON_POSITIVE).setEnabled(list.length()<tabLimit);
    }
    private String savedUrl(JSONObject state,int id){
        JSONArray list=state.optJSONArray("tabs");if(list!=null)for(int i=0;i<list.length();i++){JSONObject t=list.optJSONObject(i);if(t!=null&&t.optInt("id")==id)return t.optString("url");}
        return "https://www.google.com/";
    }
    private void apply(JSONObject state,boolean doLoad){
        if(!state.isNull("error"))return;
        JSONArray list=state.optJSONArray("tabs");if(list==null)return;
        boolean changingPage=doLoad||state.optInt("active")!=active;
        if(changingPage){exitVideo();closeFind(false);if(!swipeReveal)setChromeHidden(false);}
        Set<Integer> ids=new HashSet<>();
        for(int i=0;i<list.length();i++){JSONObject t=list.optJSONObject(i);if(t!=null)ids.add(t.optInt("id"));}
        for(Integer id:new ArrayList<>(views.keySet())){
            if(!ids.contains(id)){releaseView(id);lastUrls.remove(id);lastTitles.remove(id);}
        }
        for(Integer id:new ArrayList<>(liveHistory.keySet()))if(!ids.contains(id))forgetHistory(id);
        scrollMemory.retainTabs(ids);
        int previous=active;boolean wasExpress=expressView!=null;active=state.optInt("active");
        fromExpress.retainAll(ids);
        String target=doLoad&&!state.isNull("load")?state.optString("load"):savedUrl(state,active);
        boolean isExpress=EXPRESS.equals(target);
        boolean liveNavigation=doLoad&&!state.isNull("load")&&previous==active&&startLiveNavigation(active,target,wasExpress);
        if(wasExpress&&previous==active&&!isExpress&&!liveNavigation)fromExpress.add(active);
        if(isExpress){fromExpress.remove(active);releaseView(active);}else removeExpress();
        WebView selected=current();boolean created=selected==null&&!isExpress;
        if(created){
            for(WebView page:views.values())configureNativeSlots(page,0);
            nativeHistoryReserved=0;
            // Make room before constructing another renderer, not after loading it.
            trimResidents(Math.max(0,liveBudget-1));
            selected=createView(active);views.put(active,selected);content.addView(selected,new FrameLayout.LayoutParams(-1,-1));
        }
        enforceMemoryBudget();
        for(Map.Entry<Integer,WebView> pair:views.entrySet()){
            WebView w=pair.getValue();boolean show=!isExpress&&pair.getKey()==active;
            w.setId(show?0x1020103:View.NO_ID);
            if(show){loadingInBackground.remove(w);if(w.getVisibility()!=View.VISIBLE)w.setVisibility(View.VISIBLE);if(previous!=active||created)w.onResume();((PageView)w).resumePosition();}
            else if(w.getVisibility()!=View.INVISIBLE){((PageView)w).savePosition();if(!loadingInBackground.contains(w))w.onPause();w.setVisibility(View.INVISIBLE);}
        }
        tabLimit=state.optInt("max_tabs",tabLimit);
        if(shownCount!=list.length()){shownCount=list.length();tabCount.setCount(shownCount);}
        if(address.hasFocus()){changingFocus=true;address.clearFocus();changingFocus=false;go.setGlyph("reload","Обновить");}
        if(changingPage&&swipeReveal){chromeHidden=true;settleChrome();}
        if(isExpress){showExpress();showAddress(EXPRESS);}
        else if((doLoad&&!state.isNull("load"))||created){
            if(allowed(target)){
                showAddress(target);
                // Reuse a live document if the exact address is already open.
                if(created||(!speedMode&&!liveNavigation&&!reuseTabs)||!target.equals(selected.getUrl())||(!speedMode&&selected.getProgress()<100)){loadPositioned(selected,target,true);}
                selected.requestFocus();
            }
        }else if(selected!=null){showAddress(selected.getUrl()==null?savedUrl(state,active):selected.getUrl());}
        if(current()!=null){touchTab(active);if(!created&&(!doLoad||liveNavigation)&&(previous!=active||liveNavigation))applyCosmeticAds(current());}
        updateCompactTabs(list);
        enforceMemoryBudget();scheduleMemorySample();updateNav();sessionChanged();
    }
    private void releaseView(int id){
        lastUrls.remove(id);lastTitles.remove(id);
        WebView w=views.remove(id);tabRecency.remove(id);if(w==null)return;
        disposePage(w);
    }
    private void limitForPressure(int cap){
        pressureCap=Math.min(liveBudget,Math.max(1,cap));pressureUntil=android.os.SystemClock.elapsedRealtime()+30000;
        recoverySamples=0;liveBudget=pressureCap;enforceMemoryBudget();
    }
    @Override public void onTrimMemory(int level){
        super.onTrimMemory(level);
        // UI_HIDDEN (20) alone is not a low-memory signal.
        if(level==android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL||level>=android.content.ComponentCallbacks2.TRIM_MEMORY_COMPLETE)
            limitForPressure(1);
        else if(level==android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW||level==android.content.ComponentCallbacks2.TRIM_MEMORY_RUNNING_MODERATE||level>=android.content.ComponentCallbacks2.TRIM_MEMORY_BACKGROUND)
            limitForPressure(Math.max(1,liveBudget/2));
    }
    @Override public void onLowMemory(){super.onLowMemory();limitForPressure(1);}
    private void updateNav(){
        WebView w=current();
        updateProgress(w==null?100:w.getProgress());
    }
    private void updateProgress(int n){
        // Use the progress callback's value directly, not two extra WebView queries.
        int visible=chromeHidden||videoView!=null||n>=100?View.INVISIBLE:View.VISIBLE;
        if(visible==View.VISIBLE&&progress.getProgress()!=n)progress.setProgress(n);
        if(progress.getVisibility()!=visible)progress.setVisibility(visible);
    }
    private void pageChanged(int id,String url){
        if(destroyed||!views.containsKey(id))return;
        if(url!=null&&!url.equals(lastUrls.get(id))&&nativeUpdateTab(id,0,url)){lastUrls.put(id,url);updateCompactMetadata(id,"url",url);sessionChanged();}
        if(id==active){if(url!=null&&url.equals(lastUrls.get(id))&&!url.equals(addressUrl))showAddress(url);updateNav();}
    }
    private void loadPositioned(WebView page,String url,boolean restore){
        ((PageView)page).adDocument(url);
        ((PageView)page).preparePosition(url,restore);
        prepareCache(page,url);page.loadUrl(url);
    }
    private void loadingDiagnostics(){
        WebView page=current();
        if(page==null){dialogBuilder().setTitle("Диагностика загрузки").setMessage("Откройте веб-страницу для измерения.").setPositiveButton("OK",null).show();return;}
        PageView tracked=(PageView)page;
        TextView stats=label(tracked.timingDescription(),15,INK);stats.setPadding(dp(20),dp(12),dp(20),dp(12));
        AlertDialog dialog=dialogBuilder().setTitle("Диагностика загрузки").setView(stats).setPositiveButton("Закрыть",null).create();dialog.show();
        final long started=tracked.navigationStarted;final String url=page.getUrl();
        // Web timing query is user-initiated only, never injected continuously.
        page.evaluateJavascript("(function(){var n=performance.getEntriesByType('navigation')[0];if(!n)return null;return [Math.round(n.responseStart),Math.round(n.domContentLoadedEventEnd),Math.round(n.loadEventEnd),Math.round(n.transferSize)];})()",result->{
            if(destroyed||!dialog.isShowing()||current()!=page||started!=tracked.navigationStarted||!Objects.equals(url,page.getUrl()))return;
            try{JSONArray a=new JSONArray(result);stats.setText(tracked.timingDescription()+"\n\nNavigation Timing:\nПервый байт: "+a.getLong(0)+" мс\nDOM готов: "+a.getLong(1)+" мс\nСобытие load: "+a.getLong(2)+" мс\nПередано для HTML: "+a.getLong(3)+" байт");}catch(JSONException ignored){}
        });
    }
    private void navigateNativeHistory(WebView page,int direction){
        WebBackForwardList history=page.copyBackForwardList();
        int index=history.getCurrentIndex()+direction;
        if(index<0||index>=history.getSize())return;
        String target=history.getItemAtIndex(index).getUrl();
        PageView tracked=(PageView)page;
        // Fragment and SPA history stay native where possible.
        if(sameDocument(page.getUrl(),target)){tracked.savePosition();tracked.cancelPosition();}
        else {tracked.preparePosition(target,true);tracked.historyAwaitingStart=true;}
        tracked.adDocument(target);
        normalCache(page);page.goBackOrForward(direction);
    }
    private final class PageView extends WebView {
        final int tabId;
        volatile String adOrigin="";
        boolean cosmeticApplied;
        void adDocument(String url){String origin=nativeCacheOrigin(url==null?"":url);adOrigin=origin==null?"":origin;}
        String displayedUrl,restoreUrl;
        ScrollMemory.Point requestedPosition;
        boolean positionLoading,historyAwaitingStart;
        int savedX,savedY,positionGeneration,nativeSlots;
        boolean nativeConfigured;
        long navigationStarted,firstVisibleMs=-1,finishedMs=-1;
        String navigationUrl;
        void timingStart(String url){navigationStarted=android.os.SystemClock.elapsedRealtime();navigationUrl=url;firstVisibleMs=-1;finishedMs=-1;}
        void timingVisible(String url){if(navigationStarted>0&&firstVisibleMs<0&&Objects.equals(navigationUrl,url))firstVisibleMs=android.os.SystemClock.elapsedRealtime()-navigationStarted;}
        void timingFinished(String url){if(navigationStarted>0&&finishedMs<0&&Objects.equals(navigationUrl,url))finishedMs=android.os.SystemClock.elapsedRealtime()-navigationStarted;}
        String timingDescription(){return "От начала навигации WebView:\nНовый документ видим: "+(firstVisibleMs<0?"—":firstVisibleMs+" мс")+"\nЗагрузка завершена: "+(finishedMs<0?"—":finishedMs+" мс")+"\n\nЭто время последней загрузки, а не время повторного показа живой страницы.";}
        Runnable positionRetry;
        PageView(int tabId){super(MainActivity.this.webContext());this.tabId=tabId;}
        void savePosition(){
            if(displayedUrl!=null&&!positionLoading&&requestedPosition==null)
                scrollMemory.put(tabId,displayedUrl,savedX,savedY);
        }
        void cancelPosition(){
            positionGeneration++;
            if(positionRetry!=null){removeCallbacks(positionRetry);positionRetry=null;}
            requestedPosition=null;restoreUrl=null;historyAwaitingStart=false;
        }
        void preparePosition(String target,boolean restore){
            savePosition();cancelPosition();
            positionLoading=true;
            restoreUrl=restore?target:null;
            requestedPosition=restore?scrollMemory.get(tabId,target):null;
        }
        void positionStarted(String url){
            savePosition();
            if(historyAwaitingStart){
                historyAwaitingStart=false;
                if(positionRetry!=null){removeCallbacks(positionRetry);positionRetry=null;}
            }
            if(!Objects.equals(restoreUrl,url))cancelPosition();
            positionLoading=true;
        }
        void positionHistory(String url){
            if(positionLoading){
                // History API traversals can update the URL without a full load.
                // In that case keep Chromium's own scroll restoration, and stop
                // suppressing position tracking once the traversal settles.
                if(historyAwaitingStart&&Objects.equals(restoreUrl,url)&&positionRetry==null){
                    final int token=positionGeneration;
                    positionRetry=()->{
                        positionRetry=null;
                        if(token!=positionGeneration||!historyAwaitingStart||!Objects.equals(getUrl(),url))return;
                        cancelPosition();positionLoading=false;displayedUrl=url;
                        savedX=getScrollX();savedY=getScrollY();
                    };
                    postDelayed(positionRetry,500);
                }
                return;
            }
            if(Objects.equals(displayedUrl,url))return;
            // History API/fragment changes do not replace the native WebView.
            savePosition();cancelPosition();displayedUrl=url;
            savedX=getScrollX();savedY=getScrollY();
        }
        void positionFinished(String url){
            if(!Objects.equals(url,getUrl()))return;
            // Do not write an outgoing page's coordinates to the incoming URL.
            if(!Objects.equals(restoreUrl,url))cancelPosition();
            if(historyAwaitingStart&&positionRetry!=null){removeCallbacks(positionRetry);positionRetry=null;}
            historyAwaitingStart=false;displayedUrl=url;positionLoading=false;
            savedX=getScrollX();savedY=getScrollY();
            resumePosition();
        }
        void resumePosition(){
            if(positionLoading||requestedPosition==null||positionRetry!=null||this!=current())return;
            if(!Objects.equals(getUrl(),restoreUrl)){cancelPosition();return;}
            final int token=positionGeneration;
            positionRetry=()->restorePosition(token,0);
            post(positionRetry);
        }
        void restorePosition(int token,int attempt){
            positionRetry=null;
            if(destroyed||token!=positionGeneration||requestedPosition==null)return;
            if(this!=current()||positionLoading)return;
            if(!Objects.equals(getUrl(),restoreUrl)){cancelPosition();return;}
            ScrollMemory.Point point=requestedPosition;
            int maxX=Math.max(0,computeHorizontalScrollRange()-computeHorizontalScrollExtent());
            int maxY=Math.max(0,computeVerticalScrollRange()-computeVerticalScrollExtent());
            scrollTo(Math.min(point.x,maxX),Math.min(point.y,maxY));
            if((Math.abs((long)getScrollX()-point.x)<=2&&Math.abs((long)getScrollY()-point.y)<=2)||attempt>=3){
                cancelPosition();savedX=getScrollX();savedY=getScrollY();savePosition();return;
            }
            // Bounded retry only while late layout/images may increase the extent.
            positionRetry=()->restorePosition(token,attempt+1);
            postDelayed(positionRetry,attempt==0?120:attempt==1?350:800);
        }
        @Override protected void onScrollChanged(int x,int y,int oldX,int oldY){
            super.onScrollChanged(x,y,oldX,oldY);
            // Hot path: two integer writes only; no JNI, disk I/O or allocation.
            if(!positionLoading&&requestedPosition==null){savedX=x;savedY=y;}
        }
        @Override public boolean onTouchEvent(MotionEvent event){
            if(event.getActionMasked()==MotionEvent.ACTION_DOWN&&requestedPosition!=null){
                cancelPosition();savedX=getScrollX();savedY=getScrollY();
            }
            return super.onTouchEvent(event);
        }
    }
    private WebView createView(int id){
        ensureWebEngine();
        WebView w=new PageView(id);w.setId(0x1020103);WebSettings s=w.getSettings();
        if(nativeTurbo==null){nativeTurbo=new NativeTurbo();nativeTurbo.probe();}
        configureNativeSlots(w,0);
        if(timersSuspended&&!activityStopped){w.resumeTimers();timersSuspended=false;}
        s.setCacheMode(WebSettings.LOAD_DEFAULT);applyImagePolicy(s);applyWebAppearance(w);
        w.setRendererPriorityPolicy(WebView.RENDERER_PRIORITY_IMPORTANT,!speedMode);
        w.setOnLongClickListener(v->longPressLink(w));
        s.setJavaScriptEnabled(true);s.setDomStorageEnabled(true);s.setUseWideViewPort(true);s.setLoadWithOverviewMode(true);
        s.setBuiltInZoomControls(true);s.setDisplayZoomControls(false);s.setAllowFileAccess(false);s.setAllowContentAccess(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);s.setSafeBrowsingEnabled(true);
        s.setSupportMultipleWindows(false);s.setJavaScriptCanOpenWindowsAutomatically(false);s.setGeolocationEnabled(false);
        CookieManager.getInstance().setAcceptThirdPartyCookies(w,false);
        // Keep the installed WebView's genuine user agent. No script bridge.
        w.setWebViewClient(new WebViewClient(){
            @Override public WebResourceResponse shouldInterceptRequest(WebView view,WebResourceRequest request){
                // Background callback: only volatile snapshots and immutable Rust rules.
                // No WebView getters, UI collections, global Rust controller lock or network.
                int mode=adMode;
                if(mode==0||request.isForMainFrame())return null;
                String origin=((PageView)view).adOrigin;
                if(origin.isEmpty()||adExceptions.contains(origin))return null;
                Uri uri=request.getUrl();String scheme=uri.getScheme(),host=uri.getHost();
                if(host==null||host.length()>254||!("https".equals(scheme)||"http".equals(scheme)))return null;
                String path=uri.getEncodedPath();
                int kind=nativeAdClassify(host,path==null||path.length()>4096?"":path,mode==2);
                if(kind==0)return null;
                if(kind==1)blockedAds.incrementAndGet();else blockedTrackers.incrementAndGet();
                return new WebResourceResponse("text/plain","UTF-8",204,"No Content",Collections.emptyMap(),new java.io.ByteArrayInputStream(new byte[0]));
            }
            @Override public boolean shouldOverrideUrlLoading(WebView view,WebResourceRequest request){
                if(!request.isForMainFrame())return false;
                String url=request.getUrl().toString();
                if(views.get(id)!=view)return true; // parked documents cannot replace themselves
                String currentUrl=view.getUrl();
                int policy=nativeNavigationPolicy(currentUrl==null?"":currentUrl,url);
                if(policy==0)return true;
                if(request.isRedirect()){
                    if("GET".equals(request.getMethod()))knownGet.put(view,url);else knownGet.remove(view);
                }else if(view==current()){
                    // New same-origin links stay in the current renderer. Preserve
                    // the original Chromium navigation, referrer, sessionStorage,
                    // request context and in-memory subresource cache.
                    // Retained exact documents and explicit cross-origin user
                    // navigation may still use the live pool in Speed mode.
                    boolean newDocument=!sameDocument(currentUrl,url);
                    if(speedMode&&liveBudget>1&&((PageView)view).nativeSlots==0&&"GET".equals(request.getMethod())&&canPark(view)&&newDocument
                        &&request.hasGesture()&&(hasParkedAddress(id,url)||policy==1)){
                        apply(command("navigate",id,url),true);return true;
                    }
                    LiveHistory h=liveHistory.get(id);if(h!=null&&newDocument)discardForward(h);
                }
                PageView tracked=(PageView)view;
                // Only change the origin after a navigation remains in this WebView.
                // A custom live-history switch leaves the outgoing document untouched.
                tracked.adDocument(url);
                if(!request.isRedirect()&&!sameDocument(currentUrl,url)&&!tracked.positionLoading)tracked.preparePosition(url,false);
                // Keep cache preference only for explicitly selected GET pages.
                // Redirects may retain it only for the same normalized address.
                if(request.isRedirect()){
                    String key=cacheKeys.get(view);
                    if(key!=null&&!urlMatches(key,url))normalCache(view);
                    if(pendingGet.containsKey(view)&&!Objects.equals(pendingGet.get(view),cacheAddress(url)))pendingGet.remove(view);
                }else if("GET".equals(request.getMethod())){
                    // Native in-site navigation retains Chromium HTTP freshness and
                    // request context. Cache-first is only for explicit quick sites
                    // or reconstruction, not ordinary links to a previous URL.
                    prepareCache(view,url,false);
                }
                else {normalCache(view);knownGet.remove(view);}
                return false;
            }
            @Override public void onPageStarted(WebView view,String url,android.graphics.Bitmap icon){
                if(views.get(id)!=view)return;
                ((PageView)view).adDocument(url);
                ((PageView)view).cosmeticApplied=false;
                ((PageView)view).timingStart(url);
                ((PageView)view).positionStarted(url);
                if(!Objects.equals(url,knownGet.get(view)))knownGet.remove(view);
                String key=cacheKeys.get(view);
                if(key!=null&&!urlMatches(key,url))normalCache(view);
                if(pendingGet.containsKey(view)&&!Objects.equals(pendingGet.get(view),cacheAddress(url)))pendingGet.remove(view);
                if(findTarget==view)closeFind(false);pageChanged(id,url);
            }
            @Override public void onPageCommitVisible(WebView view,String url){if(views.get(id)==view){PageView page=(PageView)view;page.adDocument(url);page.timingVisible(url);}}
            @Override public void doUpdateVisitedHistory(WebView view,String url,boolean reload){if(views.get(id)==view){((PageView)view).positionHistory(url);pageChanged(id,url);}}
            @Override public void onPageFinished(WebView view,String url){
                if(views.get(id)!=view)return;pageChanged(id,url);
                if(!destroyed&&Objects.equals(url,view.getUrl())){
                    String pending=pendingGet.remove(view);
                    if(!memorySaver&&pending!=null&&pending.equals(cacheAddress(url)))nativeRecent(1,pending);
                    if(recentCacheViews.contains(view))normalCache(view);
                    if(loadingInBackground.remove(view)&&view!=current())view.onPause();
                    ((PageView)view).timingFinished(url);
                    ((PageView)view).positionFinished(url);
                    applyCosmeticAds(view);
                    rememberPage(view,url);
                }
            }
            @Override public void onReceivedError(WebView view,WebResourceRequest request,WebResourceError error){
                if(request.isForMainFrame()&&views.get(id)==view){normalCache(view);knownGet.remove(view);}
            }
            @Override public void onReceivedHttpError(WebView view,WebResourceRequest request,WebResourceResponse error){
                if(request.isForMainFrame()&&views.get(id)==view){normalCache(view);knownGet.remove(view);}
            }
            @Override public void onReceivedSslError(WebView view,SslErrorHandler handler,SslError error){handler.cancel();}
            @Override public boolean onRenderProcessGone(WebView view,RenderProcessGoneDetail detail){
                cacheKeys.remove(view);pendingGet.remove(view);recentCacheViews.remove(view);loadingInBackground.remove(view);
                if(videoOwner==view)exitVideo();
                if(findTarget==view){findTarget=null;if(pendingFind!=null){uiHandler.removeCallbacks(pendingFind);pendingFind=null;}findInput.setText("");findStatus.setText("");findPanel.setVisibility(View.GONE);settleChrome();}
                boolean selected=views.get(id)==view;
                if(selected){views.remove(id);tabRecency.remove(id);lastUrls.remove(id);lastTitles.remove(id);}
                else for(Iterator<LivePage> it=parked.iterator();it.hasNext();){LivePage p=it.next();if(p.view==view){p.view=null;it.remove();break;}}
                ((PageView)view).savePosition();((PageView)view).cancelPosition();
                knownGet.remove(view);content.removeView(view);view.destroy();
                if(!destroyed&&selected&&id==active){
                    // Wait for user interaction before recreating a crashed renderer.
                    Toast.makeText(MainActivity.this,"Веб-движок остановлен. Выберите вкладку снова.",Toast.LENGTH_LONG).show();
                    updateNav();
                }return true;
            }
        });
        w.setWebChromeClient(new WebChromeClient(){
            @Override public void onProgressChanged(WebView view,int n){if(!destroyed&&!activityStopped&&view==current())updateProgress(n);}
            @Override public void onReceivedIcon(WebView view,android.graphics.Bitmap icon){updateCompactIcon(id,view,icon);}
            @Override public void onReceivedTitle(WebView view,String title){
                if(destroyed||views.get(id)!=view||title==null||title.equals(lastTitles.get(id)))return;
                if(nativeUpdateTab(id,1,title)){lastTitles.put(id,title);updateCompactMetadata(id,"title",title);sessionChanged();}
                // Titles are read from Rust only when the tab list is opened.
            }
            @Override public void onShowCustomView(View view,CustomViewCallback callback){enterVideo(w,view,callback);}
            @Override public void onHideCustomView(){if(videoOwner==w)exitVideo();}
            @Override public void onPermissionRequest(PermissionRequest request){request.deny();}
        });
        w.setDownloadListener((url,ua,disposition,mime,length)->{if(!destroyed&&w==current())download(url,ua,disposition,mime);});
        return w;
    }
    @Override public void onBackPressed(){if(videoView!=null){exitVideo();return;}if(findTarget!=null){closeFind(true);return;}if(expressSearch!=null&&expressSearch.hasFocus()){root.requestFocus();return;}if(address.hasFocus()){address.clearFocus();WebView page=current();if(page!=null)page.requestFocus();return;}navigateBack();}
    @Override protected void onStart(){super.onStart();activityStopped=false;resumeTimers();}
    @Override protected void onPause(){super.onPause();settleChrome();uiHandler.removeCallbacks(saveTask);savePending=false;saveLocal();WebView w=current();if(w!=null){((PageView)w).savePosition();w.onPause();}if(webEngineInitialized)flushCookiesAsync();}
    @Override protected void onStop(){activityStopped=true;cancelMemorySample();enforceMemoryBudget();if(!isChangingConfigurations())suspendTimers();super.onStop();}
    @Override protected void onResume(){super.onResume();WebView w=current();if(w!=null)w.onResume();enforceMemoryBudget();scheduleMemorySample();updateNav();}
    @Override protected void onDestroy(){resumeTimers();exitVideo();cancelChromeAnimation();destroyed=true;closeSettings();compactIcons.clear();imageWorker.shutdownNow();memoryWorker.shutdownNow();closeFind(false);uiHandler.removeCallbacksAndMessages(null);evictParked(0);liveHistory.clear();for(Integer id:new ArrayList<>(views.keySet()))releaseView(id);tabRecency.clear();scrollMemory.clear();super.onDestroy();}
}
