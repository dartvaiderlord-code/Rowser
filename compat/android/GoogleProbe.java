package org.rowser.compat.test;
import android.app.*;
import android.content.*;
import android.os.*;
import android.webkit.WebView;
import android.webkit.WebBackForwardList;
import android.view.MotionEvent;
import android.view.View;
import android.widget.EditText;
import java.util.concurrent.*;
import org.json.*;

public final class GoogleProbe extends Instrumentation{
    @Override public void onCreate(Bundle args){super.onCreate(args);start();}
    private static final String FIXTURE="http://127.0.0.1:8765/";
    private static final class GoogleBlocked extends Exception{
        GoogleBlocked(String reason){super(reason);}
    }
    private boolean localPassed=false;
    private Activity activity;
    private WebView web;
    private String evaluate(String js)throws Exception{
        CountDownLatch latch=new CountDownLatch(1);
        String[] result={null};
        runOnMainSync(()->web.evaluateJavascript(js,v->{result[0]=v;latch.countDown();}));
        if(!latch.await(10,TimeUnit.SECONDS))throw new Exception("JavaScript timeout");
        return result[0];
    }
    private JSONObject json(String js)throws Exception{return new JSONObject(new JSONTokener(evaluate(js)).nextValue().toString());}
    private void navigate(String input){
        dismissSettingsForProbe();
        runOnMainSync(()->{
            EditText address=activity.findViewById(0x1020101);
            address.requestFocus();address.setText(input);activity.findViewById(0x1020102).performClick();
        });
    }
    // Search all anchors in the rendered document, not the first 500 links.
    // Accept only a real, visible (possibly below the fold) HTTPS anchor for the requested domain.
    // Shared resolver for discovery AND click selection. Google currently serves /goto.
    private static final String LINK_RESOLVER="function resultUrl(link){let u=new URL(link.href,location.href);if(u.hostname==='www.google.com'&&u.protocol==='https:'&&(u.pathname==='/url'||u.pathname==='/goto')){const dest=u.searchParams.get('url')||u.searchParams.get('q');if(!dest)return null;try{u=new URL(dest);}catch(e){return null;}}return u.protocol==='https:'?u:null;}";
    private String findLinkScript(String expected){
        return "(function(){"+LINK_RESOLVER+"const want="+JSONObject.quote(expected)+";const a=document.querySelectorAll('a[href]');let match='',anchor='',external=0,hidden=0;"+
          "const hosts=new Set(),samples=[];let errors=0;for(const link of a){try{let u=new URL(link.href,location.href);if(samples.length<40)samples.push({host:u.hostname,path:u.pathname.slice(0,100),label:(link.innerText||'').trim().slice(0,80),params:Array.from(u.searchParams.keys()).slice(0,10)});"+
          "const raw=u;u=resultUrl(link);let host=u?u.hostname:'';"+
          "if(!u&&raw.protocol==='https:'&&raw.hostname==='www.google.com'&&raw.pathname==='/goto'&&raw.searchParams.has('url')){"+
          "for(const line of (link.innerText||'').split('\\n')){try{const citation=new URL(line.trim().split(/\\s/)[0]);if(citation.protocol==='https:'&&(citation.hostname===want||citation.hostname.endsWith('.'+want))){u=citation;host=u.hostname;break;}}catch(e){}}}"+
          "if(!u)continue;if(!host.endsWith('.google.com')&&host!=='google.com'){external++;if(hosts.size<25)hosts.add(host);}"+
          "if(host!==want&&!host.endsWith('.'+want))continue;const r=link.getBoundingClientRect();const style=getComputedStyle(link);"+
          "if(r.width<=0||r.height<=0||style.visibility==='hidden'||style.display==='none'){hidden++;continue;}"+
          "if(!link.innerText.trim()&&!link.getAttribute('aria-label')&&!link.querySelector('img[alt]'))continue;match=u.href;anchor=raw.href;break;"+
          "}catch(e){errors++;}}return JSON.stringify({url:location.href,title:document.title,ready:document.readyState,links:a.length,external:external,hosts:Array.from(hosts),hidden: hidden,errors:errors,samples:samples,destination:match,anchor:anchor,text:document.body?document.body.innerText.slice(0,700):''});})()";
    }
    private JSONObject waitFor(String expected,boolean search)throws Exception{
        long deadline=SystemClock.elapsedRealtime()+45000;
        JSONObject last=new JSONObject();int iteration=0;
        while(SystemClock.elapsedRealtime()<deadline){
            SystemClock.sleep(900);iteration++;
            try{
                last=json(findLinkScript(expected));
                android.net.Uri u=android.net.Uri.parse(last.optString("url"));String host=u.getHost();
                if(search&&"www.google.com".equals(host)&&u.getPath()!=null&&u.getPath().startsWith("/sorry/"))
                    throw new GoogleBlocked("Google unusual traffic challenge");
                if(search&&"consent.google.com".equals(host))throw new GoogleBlocked("Google consent interaction required");
                // Dynamic Google pages may have long-lived loading resources. Don't require readyState=complete.
                if(search){
                    if("www.google.com".equals(host)&&"/search".equals(u.getPath())&&!last.optString("destination").isEmpty())return last;
                    if("www.google.com".equals(host)&&"/search".equals(u.getPath())&&iteration%3==0){
                        evaluate("window.scrollBy(0,Math.max(300,innerHeight*0.85)); true;");
                    }
                }else if(host!=null&&(host.equals(expected)||host.endsWith("."+expected))
                        &&!last.optString("text").trim().isEmpty()&&!"loading".equals(last.optString("ready")))return last;
                if(iteration%5==0)System.out.println("ROWSER_DEVICE polling "+last);
            }catch(GoogleBlocked e){throw e;}catch(Exception e){if(iteration%5==0)System.out.println("ROWSER_DEVICE probe error "+e);}
        }
        throw new Exception("Expected "+expected+"; last DOM="+last);
    }
    private void awaitValue(String js,String expected)throws Exception{
        long deadline=SystemClock.elapsedRealtime()+15000;
        String last="";
        Object wanted=new JSONTokener(expected).nextValue();
        while(SystemClock.elapsedRealtime()<deadline){
            SystemClock.sleep(300);
            try{
                last=evaluate(js);
                Object actual=new JSONTokener(last).nextValue();
                if(java.util.Objects.equals(wanted,actual))return;
            }catch(Exception ignored){}
        }
        throw new Exception("Local fixture mismatch, expected "+expected+" got "+last);
    }
    private void touch(float x,float y){touch(x,y,60);}
    private void touch(float x,float y,long hold){
        long down=SystemClock.uptimeMillis();
        MotionEvent press=MotionEvent.obtain(down,down,MotionEvent.ACTION_DOWN,x,y,0);
        MotionEvent release=MotionEvent.obtain(down,down+hold,MotionEvent.ACTION_UP,x,y,0);
        press.setSource(android.view.InputDevice.SOURCE_TOUCHSCREEN);
        release.setSource(android.view.InputDevice.SOURCE_TOUCHSCREEN);
        try{sendPointerSync(press);SystemClock.sleep(hold);sendPointerSync(release);}
        finally{press.recycle();release.recycle();}
        waitForIdleSync();
    }
    private void tapMenuItem(String title)throws Exception{
        dismissSettingsForProbe();SystemClock.sleep(350);revealToolbarIfNeeded();tapToolbar(0x1020107);
        String category=null;
        if(java.util.Arrays.asList("Адресная строка","Вкладки и быстрый доступ").contains(title))category="Навигация";
        else if(java.util.Arrays.asList("Стартовая страница","Поисковик по умолчанию","При запуске").contains(title))category="Главная и поиск";
        else if(java.util.Arrays.asList("Производительность","Аккумулятор и загрузка").contains(title))category="Производительность";
        else if(java.util.Arrays.asList("Кэш и данные сайтов","Блокировка рекламы").contains(title))category="Конфиденциальность";
        else if(java.util.Arrays.asList("Кэш отдельных сайтов","Быстрое открытие").contains(title))category="Кэш и данные";
        else if(java.util.Arrays.asList("Оперативная память","Диагностика загрузки").contains(title))category="Диагностика";
        if(category!=null){tapText("Настройки");tapText(category);}
        else if(java.util.Arrays.asList("Показать изображения","Найти на странице","Добавить в закладки","Удалить из закладок","Копировать адрес","Поделиться страницей","Вставить и перейти").contains(title))tapText("Действия со страницей");
        tapText(title);
    }
    private void tapText(String title)throws Exception{
        long deadline=SystemClock.elapsedRealtime()+7000;long lastScroll=0;
        while(SystemClock.elapsedRealtime()<deadline){
            java.util.List<android.view.accessibility.AccessibilityNodeInfo> roots=new java.util.ArrayList<>();
            android.view.accessibility.AccessibilityNodeInfo activeRoot=getUiAutomation().getRootInActiveWindow();
            if(activeRoot!=null)roots.add(activeRoot);
            for(android.view.accessibility.AccessibilityWindowInfo window:getUiAutomation().getWindows()){
                if(window.getType()==android.view.accessibility.AccessibilityWindowInfo.TYPE_APPLICATION){
                    android.view.accessibility.AccessibilityNodeInfo other=window.getRoot();if(other!=null)roots.add(other);
                }
            }
            for(android.view.accessibility.AccessibilityNodeInfo root:roots){
                java.util.List<android.view.accessibility.AccessibilityNodeInfo> nodes=root.findAccessibilityNodeInfosByText(title);
                for(android.view.accessibility.AccessibilityNodeInfo n:nodes){
                    if((title.equalsIgnoreCase(n.getText()==null?"":n.getText().toString())||title.equalsIgnoreCase(n.getContentDescription()==null?"":n.getContentDescription().toString()))&&n.isEnabled()&&n.isVisibleToUser()){
                        android.graphics.Rect rect=new android.graphics.Rect();n.getBoundsInScreen(rect);
                        if(rect.width()>0&&rect.height()>0){touch(rect.centerX(),rect.centerY());SystemClock.sleep(300);return;}
                    }
                }
                long now=SystemClock.elapsedRealtime();
                if(now-lastScroll>700){
                    android.view.accessibility.AccessibilityNodeInfo list=scrollableNode(root);
                    if(list!=null&&list.performAction(android.view.accessibility.AccessibilityNodeInfo.ACTION_SCROLL_FORWARD))lastScroll=now;
                }
            }
            SystemClock.sleep(150);
        }
        throw new Exception("Menu action not found: "+title);
    }
    private android.view.accessibility.AccessibilityNodeInfo scrollableNode(android.view.accessibility.AccessibilityNodeInfo node){
        if(node==null)return null;
        if(node.isScrollable()&&node.isVisibleToUser())return node;
        for(int i=0;i<node.getChildCount();i++){
            android.view.accessibility.AccessibilityNodeInfo result=scrollableNode(node.getChild(i));
            if(result!=null)return result;
        }
        return null;
    }
    private void awaitVisible(int id)throws Exception{
        long deadline=SystemClock.elapsedRealtime()+5000;
        while(SystemClock.elapsedRealtime()<deadline){
            boolean[] visible={false};
            runOnMainSync(()->{View v=activity.findViewById(id);visible[0]=v!=null&&v.isShown()&&v.isEnabled()&&v.getWidth()>0&&v.getHeight()>0;});
            if(visible[0])return;
            SystemClock.sleep(120);
        }
        throw new Exception("View did not become visible: "+Integer.toHexString(id));
    }
    private void revealToolbarIfNeeded()throws Exception{
        boolean[] shown={false};int[] bounds=new int[4];
        runOnMainSync(()->{View v=activity.findViewById(0x1020107);shown[0]=v!=null&&v.isShown()&&v.getHeight()>0;
            View page=activity.findViewById(0x1020103);if(page!=null){int[] xy=new int[2];page.getLocationOnScreen(xy);bounds[0]=xy[0];bounds[1]=xy[1];bounds[2]=page.getWidth();bounds[3]=page.getHeight();}
        });
        if(!shown[0]&&bounds[2]>100&&bounds[3]>160){
            int x=bounds[0]+bounds[2]/2,y=bounds[1]+bounds[3]/3;
            boolean swipe=activity.getPreferences(android.content.Context.MODE_PRIVATE).getBoolean("swipe_reveal",false);
            if(swipe)shellCommand("input swipe "+(bounds[0]+bounds[2]/4)+" "+y+" "+(bounds[0]+bounds[2]*3/4)+" "+y+" 250");
            else shellCommand("input swipe "+x+" "+y+" "+x+" "+(y+bounds[3]/3)+" 250");
            SystemClock.sleep(400);
        }
    }
    private void dismissSettingsForProbe(){
        runOnMainSync(()->{try{java.lang.reflect.Method close=activity.getClass().getDeclaredMethod("closeSettings");close.setAccessible(true);close.invoke(activity);}catch(Exception e){throw new AssertionError(e);}});
    }
    private void tapToolbar(int id)throws Exception{
        dismissSettingsForProbe();
        awaitVisible(id);
        int[] location=new int[2];boolean[] enabled={false};
        runOnMainSync(()->{
            View v=activity.findViewById(id);
            if(v!=null&&v.isShown()&&v.isEnabled()){
                v.getLocationOnScreen(location);location[0]+=v.getWidth()/2;location[1]+=v.getHeight()/2;
                enabled[0]=true;
            }
        });
        if(!enabled[0])throw new Exception("Navigation button disabled: "+Integer.toHexString(id)+" history="+history());
        touch(location[0],location[1]);
    }
    // Query only geometry, then inject a real touchscreen gesture. JS .click()
    // is not a trusted user gesture and Chromium may skip history entries.
    private void tapElement(String expression)throws Exception{pressElement(expression,60);}
    private void pressElement(String expression,long hold)throws Exception{
        String script="(function(){let e="+expression+";if(!e)return false;e.scrollIntoView({block:'center',inline:'center',behavior:'instant'});return true;})()";
        if(!"true".equals(evaluate(script)))throw new Exception("Tap target missing");
        SystemClock.sleep(300);
        JSONObject rect=json("(function(){let e="+expression+";if(!e)return JSON.stringify({ok:false});let r=e.getBoundingClientRect(),v=window.visualViewport;let x=(r.left+r.right)/2-(v?v.offsetLeft:0),y=(r.top+r.bottom)/2-(v?v.offsetTop:0);let width=v?v.width:innerWidth,height=v?v.height:innerHeight;return JSON.stringify({ok:r.width>0&&r.height>0&&x>0&&y>0&&x<width&&y<height,x:x,y:y,width:width,height:height});})()");
        if(!rect.optBoolean("ok"))throw new Exception("Tap target outside viewport: "+rect);
        int[] pos=new int[4];
        runOnMainSync(()->{web.getLocationOnScreen(pos);pos[2]=web.getWidth();pos[3]=web.getHeight();});
        float scale=(float)(pos[2]/rect.getDouble("width"));
        float x=pos[0]+(float)rect.getDouble("x")*scale;
        float y=pos[1]+(float)rect.getDouble("y")*scale;
        if(scale<=0||x<=pos[0]||y<=pos[1]||x>=pos[0]+pos[2]||y>=pos[1]+pos[3])throw new Exception("Mapped tap outside WebView");
        touch(x,y,hold);
    }
    private void swipePage(float startX,float startY,float endX,float endY){
        int[] pos=new int[4];
        runOnMainSync(()->{web.getLocationOnScreen(pos);pos[2]=web.getWidth();pos[3]=web.getHeight();});
        long down=SystemClock.uptimeMillis();
        for(int step=0;step<=12;step++){
            float fraction=step/12f;
            float x=pos[0]+pos[2]*(startX+(endX-startX)*fraction);
            float y=pos[1]+pos[3]*(startY+(endY-startY)*fraction);
            int action=step==0?MotionEvent.ACTION_DOWN:step==12?MotionEvent.ACTION_UP:MotionEvent.ACTION_MOVE;
            MotionEvent event=MotionEvent.obtain(down,SystemClock.uptimeMillis(),action,x,y,0);
            event.setSource(android.view.InputDevice.SOURCE_TOUCHSCREEN);
            try{sendPointerSync(event);}finally{event.recycle();}
            if(step!=12)SystemClock.sleep(25);
        }
        waitForIdleSync();
    }
    private void awaitChrome(boolean visible,int viewportHeight,String cssHeight)throws Exception{
        long deadline=SystemClock.elapsedRealtime()+4000;
        while(SystemClock.elapsedRealtime()<deadline){
            boolean[] shown={false};int[] height={0};
            runOnMainSync(()->{
                View bar=activity.findViewById(0x102010b);
                shown[0]=bar.isShown();height[0]=web.getHeight();
            });
            if(height[0]!=viewportHeight)throw new Exception("Native WebView resized: "+height[0]+" vs "+viewportHeight);
            if(shown[0]==visible){
                SystemClock.sleep(250);
                awaitValue("innerHeight",cssHeight);
                awaitValue("window.resizeCount","0");
                return;
            }
            SystemClock.sleep(80);
        }
        throw new Exception("Toolbar visibility did not become "+visible);
    }
    private void chromeAcceptance()throws Exception{
        navigate(FIXTURE+"scroll.html");awaitValue("document.title","\"Rowser scroll\"");
        awaitValue("document.readyState","\"complete\"");
        SystemClock.sleep(500);
        int[] height={0};runOnMainSync(()->height[0]=web.getHeight());
        String cssHeight=evaluate("innerHeight");
        evaluate("window.resizeCount=0;window.addEventListener('resize',()=>window.resizeCount++);true;");
        swipePage(.5f,.68f,.5f,.24f);awaitChrome(false,height[0],cssHeight);
        swipePage(.5f,.25f,.5f,.68f);awaitChrome(true,height[0],cssHeight);
        tapMenuItem("Адресная строка");tapText("Свайп влево или вправо: скрыть / показать");
        awaitChrome(false,height[0],cssHeight);
        swipePage(.5f,.68f,.5f,.24f);awaitChrome(false,height[0],cssHeight);
        swipePage(.25f,.45f,.75f,.45f);awaitChrome(true,height[0],cssHeight);
        swipePage(.25f,.45f,.75f,.45f);awaitChrome(false,height[0],cssHeight);
        swipePage(.75f,.45f,.25f,.45f);awaitChrome(true,height[0],cssHeight);
        swipePage(.75f,.45f,.25f,.45f);awaitChrome(false,height[0],cssHeight);
        swipePage(.25f,.45f,.75f,.45f);awaitChrome(true,height[0],cssHeight);
        navigate(FIXTURE+"next.html");awaitValue("document.title","\"Rowser next\"");
        evaluate("window.resizeCount=0;true;");
        awaitChrome(false,height[0],evaluate("innerHeight"));
        swipePage(.25f,.45f,.75f,.45f);awaitChrome(true,height[0],cssHeight);
        tapMenuItem("Адресная строка");tapText("Прокрутка: вниз скрыть, вверх показать");
        System.out.println("ROWSER_CHROME_PASS stable native and CSS viewport, zero resize events, both gestures");
    }
    private String startupReport="",cacheReport="",extraReport="";
    // Use the real native confirmation dialog and its registered positive
    // action, without relying on unreliable accessibility text matching.
    private void setQuickThroughDialog(String url,boolean enabled)throws Exception{
        java.lang.reflect.Method method=activity.getClass().getDeclaredMethod("toggleQuick",String.class);
        method.setAccessible(true);
        AlertDialog[] dialog={null};
        runOnMainSync(()->{
            try{dialog[0]=(AlertDialog)method.invoke(activity,url);}
            catch(ReflectiveOperationException e){throw new AssertionError(e);}
        });
        if(enabled){
            if(dialog[0]==null)throw new Exception("Quick mode did not show confirmation");
            runOnMainSync(()->{
                android.widget.Button button=dialog[0].getButton(AlertDialog.BUTTON_POSITIVE);
                if(!dialog[0].isShowing()||button==null||!button.performClick())throw new AssertionError("Quick confirmation click failed");
            });
            waitForIdleSync();
        }else if(dialog[0]!=null)throw new Exception("Quick mode did not turn off");
        if(activity.getPreferences(Context.MODE_PRIVATE).getStringSet("quick_sites",java.util.Collections.emptySet()).contains(url)!=enabled)
            throw new Exception("Quick preference not persisted");
    }
    private void recreateWebViewThroughExpress(String next)throws Exception{
        java.lang.reflect.Method command=activity.getClass().getDeclaredMethod("command",String.class,int.class,String.class);
        java.lang.reflect.Method apply=activity.getClass().getDeclaredMethod("apply",JSONObject.class,boolean.class);
        command.setAccessible(true);apply.setAccessible(true);
        WebView previous=web;
        runOnMainSync(()->{
            try{apply.invoke(activity,command.invoke(activity,"express",0,""),true);}
            catch(ReflectiveOperationException e){throw new AssertionError(e);}
        });
        awaitVisible(0x102010c);
        runOnMainSync(()->{if(activity.findViewById(0x1020103)!=null||previous.getParent()!=null)throw new AssertionError("Old WebView still attached");});
        navigate(next);awaitVisible(0x1020103);
        runOnMainSync(()->web=activity.findViewById(0x1020103));
        if(web==previous)throw new Exception("Expected a newly created WebView");
    }
    private int currentCacheMode(){
        int[] mode={-99};runOnMainSync(()->mode[0]=web.getSettings().getCacheMode());return mode[0];
    }
    private String currentVersion()throws Exception{
        return evaluate("document.getElementById('version').textContent");
    }
    private void siteCacheAcceptance()throws Exception{
        java.lang.reflect.Method set=activity.getClass().getDeclaredMethod("setSiteCacheMode",String.class,int.class);set.setAccessible(true);
        String url=FIXTURE+"cache-probe.html?site-policy";
        navigate(url);awaitValue("document.title","\"Rowser cache\"");awaitValue("document.readyState","\"complete\"");
        String before=currentVersion();
        runOnMainSync(()->{try{set.invoke(activity,url,1);}catch(Exception e){throw new AssertionError(e);}});
        try{
            SystemClock.sleep(1200);recreateWebViewThroughExpress(url);
            awaitValue("document.title","\"Rowser cache\"");awaitValue("document.readyState","\"complete\"");
            if(before.equals(currentVersion())||currentCacheMode()!=android.webkit.WebSettings.LOAD_DEFAULT)
                throw new Exception("HTTP site policy served stale recent response");
            runOnMainSync(()->{try{set.invoke(activity,url,2);}catch(Exception e){throw new AssertionError(e);}});
            navigate(FIXTURE+"cache-probe.html?site-warm");awaitValue("location.search","\"?site-warm\"");awaitValue("document.readyState","\"complete\"");
            String warm=currentVersion();
            SystemClock.sleep(1200);recreateWebViewThroughExpress(FIXTURE+"cache-probe.html?site-warm");
            awaitValue("location.search","\"?site-warm\"");awaitValue("document.getElementById('version').textContent",warm);
            extraReport+="ROWSER_SITE_CACHE_PASS http_validation=PASS opt_in_recent=PASS\n";
        }finally{runOnMainSync(()->{try{set.invoke(activity,url,0);}catch(Exception e){throw new AssertionError(e);}});}
    }
    private void cacheAcceptance()throws Exception{
        String url=FIXTURE+"cache-probe.html?stale";
        navigate(url);awaitValue("document.title","\"Rowser cache\"");
        awaitValue("document.readyState","\"complete\"");
        String first=currentVersion();
        if(first==null||!first.matches("\"[0-9]+\""))throw new Exception("Invalid fixture version: "+first);
        setQuickThroughDialog(url,true);
        // The server has max-age=0; wait so the cached response is stale.
        SystemClock.sleep(1200);
        recreateWebViewThroughExpress(url);
        awaitValue("document.title","\"Rowser cache\"");
        awaitValue("document.readyState","\"complete\"");
        awaitValue("document.getElementById('version').textContent",first);
        if(currentCacheMode()!=android.webkit.WebSettings.LOAD_CACHE_ELSE_NETWORK)throw new Exception("Cache-first mode not applied");
        tapElement("document.getElementById('action')");awaitValue("document.getElementById('action').textContent","\"clicked\"");
        // Stay on the cached version: no scheduled refresh or screenshot overlay.
        SystemClock.sleep(1800);awaitValue("document.getElementById('version').textContent",first);
        awaitValue("document.getElementById('action').textContent","\"clicked\"");
        runOnMainSync(()->{
            EditText address=activity.findViewById(0x1020101);address.clearFocus();web.requestFocus();
            activity.findViewById(0x1020102).performClick();
        });
        long deadline=SystemClock.elapsedRealtime()+12000;String updated=first;
        while(SystemClock.elapsedRealtime()<deadline){
            SystemClock.sleep(300);
            try{updated=currentVersion();if(!first.equals(updated)&&updated.matches("\"[0-9]+\""))break;}catch(Exception ignored){}
        }
        if(first.equals(updated)||!updated.matches("\"[0-9]+\""))throw new Exception("Manual refresh did not retrieve a fresh version");
        awaitValue("document.readyState","\"complete\"");
        recreateWebViewThroughExpress(url);awaitValue("document.title","\"Rowser cache\"");
        awaitValue("document.getElementById('version').textContent",updated);
        setQuickThroughDialog(url,false);
        navigate(FIXTURE+"next.html");awaitValue("document.title","\"Rowser next\"");
        awaitValue("document.readyState","\"complete\"");
        long normalDeadline=SystemClock.elapsedRealtime()+3000;
        while(currentCacheMode()!=android.webkit.WebSettings.LOAD_DEFAULT&&SystemClock.elapsedRealtime()<normalDeadline)SystemClock.sleep(100);
        if(currentCacheMode()!=android.webkit.WebSettings.LOAD_DEFAULT)throw new Exception("Cache policy leaked to ordinary page");
        String miss=FIXTURE+"cache-probe.html?miss";
        setQuickThroughDialog(miss,true);recreateWebViewThroughExpress(miss);
        awaitValue("document.title","\"Rowser cache\"");awaitValue("document.readyState","\"complete\"");
        if(currentCacheMode()!=android.webkit.WebSettings.LOAD_CACHE_ELSE_NETWORK||!currentVersion().matches("\"[0-9]+\""))
            throw new Exception("Cache miss did not fall back to network");
        setQuickThroughDialog(miss,false);
        navigate(FIXTURE+"next.html");awaitValue("document.title","\"Rowser next\"");
        String recentUrl=FIXTURE+"cache-probe.html?recent";
        navigate(recentUrl);awaitValue("document.title","\"Rowser cache\"");awaitValue("document.readyState","\"complete\"");
        String recentVersion=currentVersion();SystemClock.sleep(1000);
        recreateWebViewThroughExpress(recentUrl);
        awaitValue("document.title","\"Rowser cache\"");
        awaitValue("document.getElementById('version').textContent",recentVersion);
        cacheReport="ROWSER_CACHE_PASS recent=PASS stale="+first+" refreshed="+updated+" interactive=PASS recreated_webview=PASS cache_miss=PASS normal_policy=PASS";
        System.out.println(cacheReport);
    }
    private void imageAcceptance()throws Exception{
        navigate(FIXTURE+"images.html");awaitValue("document.title","\"Rowser images\"");
        awaitValue("document.getElementById('ordinary').naturalWidth","2");
        pressElement("document.getElementById('ordinary')",1000);
        tapText("Копировать изображение");
        long deadline=SystemClock.elapsedRealtime()+15000;
        boolean copied=false;
        while(SystemClock.elapsedRealtime()<deadline){
            boolean[] valid={false};
            runOnMainSync(()->{
                try{
                    android.content.ClipboardManager cb=(android.content.ClipboardManager)activity.getSystemService(android.content.Context.CLIPBOARD_SERVICE);
                    android.content.ClipData clip=cb.getPrimaryClip();
                    if(clip==null||!clip.getDescription().hasMimeType("image/png"))return;
                    android.net.Uri uri=clip.getItemAt(0).getUri();
                    if(uri==null||!"org.rowser.compat.clipimages".equals(uri.getAuthority()))return;
                    try(java.io.InputStream in=activity.getContentResolver().openInputStream(uri)){
                        byte[] header=new byte[8];new java.io.DataInputStream(in).readFully(header);
                        valid[0]=java.util.Arrays.equals(header,new byte[]{(byte)137,80,78,71,13,10,26,10});
                    }
                }catch(Exception ignored){}
            });
            if(valid[0]){copied=true;break;}
            SystemClock.sleep(350);
        }
        if(!copied)throw new Exception("Image clipboard did not provide readable PNG bytes");
        SystemClock.sleep(1500);
        pressElement("document.getElementById('linked')",1000);
        tapText("Скачать изображение");
        boolean saved=false;
        deadline=SystemClock.elapsedRealtime()+15000;
        while(SystemClock.elapsedRealtime()<deadline){
            android.net.Uri collection=android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
            try(android.database.Cursor cursor=activity.getContentResolver().query(collection,new String[]{"_id","mime_type","_size"},"relative_path=? AND is_pending=0",new String[]{"Pictures/Rowser/"},null)){
                if(cursor!=null&&cursor.moveToFirst()&&"image/png".equals(cursor.getString(1))&&cursor.getLong(2)>8){saved=true;break;}
            }
            SystemClock.sleep(350);
        }
        if(!saved)throw new Exception("Image did not appear in Pictures/Rowser");
        System.out.println("ROWSER_IMAGE_PASS clipboard PNG bytes and linked-image gallery save");
    }
    private int residentViews(){
        int[] count={0};
        runOnMainSync(()->{
            android.view.ViewGroup container=(android.view.ViewGroup)web.getParent();
            for(int i=0;i<container.getChildCount();i++)if(container.getChildAt(i) instanceof WebView)count[0]++;
        });return count[0];
    }
    private String performanceReport="",energyReport="";
    private void shellCommand(String command)throws Exception{
        try(android.os.ParcelFileDescriptor fd=getUiAutomation().executeShellCommand(command);
            java.io.InputStream in=new java.io.FileInputStream(fd.getFileDescriptor())){
            byte[] buf=new byte[512];while(in.read(buf)!=-1){}
        }
    }
    private boolean suspendedTimers()throws Exception{
        java.lang.reflect.Field field=activity.getClass().getDeclaredField("timersSuspended");field.setAccessible(true);
        boolean[] value={false};runOnMainSync(()->{try{value[0]=field.getBoolean(null);}catch(IllegalAccessException e){throw new AssertionError(e);}});
        return value[0];
    }
    private void waitTimers(boolean expected)throws Exception{
        long deadline=SystemClock.elapsedRealtime()+8000;
        while(SystemClock.elapsedRealtime()<deadline){
            if(suspendedTimers()==expected)return;SystemClock.sleep(120);
        }
        throw new Exception("Timer lifecycle did not reach suspended="+expected);
    }
    private void comfortTwoAcceptance()throws Exception{
        java.lang.reflect.Method bottom=activity.getClass().getDeclaredMethod("setBottomAddress",boolean.class);bottom.setAccessible(true);
        java.lang.reflect.Method compact=activity.getClass().getDeclaredMethod("setCompactTabs",boolean.class);compact.setAccessible(true);
        java.lang.reflect.Method webTheme=activity.getClass().getDeclaredMethod("setWebThemeMode",int.class);webTheme.setAccessible(true);
        navigate(FIXTURE+"next.html?comfort2");runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("location.search","\"?comfort2\"");awaitValue("document.readyState","\"complete\"");
        final WebView original=web;evaluate("window.comfortTwoMarker=54;true");
        java.lang.reflect.Method cmd=activity.getClass().getDeclaredMethod("command",String.class,int.class,String.class);cmd.setAccessible(true);
        java.lang.reflect.Method apply=activity.getClass().getDeclaredMethod("apply",JSONObject.class,boolean.class);apply.setAccessible(true);
        java.lang.reflect.Method mode=activity.getClass().getDeclaredMethod("setPerformanceMode",int.class);mode.setAccessible(true);
        final int[] extra={0};
        try{
            runOnMainSync(()->{try{
                bottom.invoke(activity,true);compact.invoke(activity,true);webTheme.invoke(activity,3);
                JSONObject state=(JSONObject)cmd.invoke(activity,"state",0,"");
                if(state.getJSONArray("tabs").length()==1){JSONObject added=(JSONObject)cmd.invoke(activity,"open_background",0,FIXTURE+"next.html?compact-test");extra[0]=added.getJSONArray("tabs").getJSONObject(1).getInt("id");apply.invoke(activity,added,false);}
            }catch(Exception e){throw new AssertionError(e);}});
            waitForIdleSync();
            runOnMainSync(()->{
                View strip=activity.findViewById(0x1020110),address=activity.findViewById(0x1020101);
                if(strip==null||!strip.isShown()||address==null||activity.findViewById(0x1020103)!=original)throw new AssertionError("Bottom controls or resident WebView missing");
                int[] a=new int[2],b=new int[2];address.getLocationOnScreen(a);strip.getLocationOnScreen(b);
                if(a[1]<=original.getHeight()/2||b[1]<=a[1])throw new AssertionError("Bottom control placement");
                if(android.os.Build.VERSION.SDK_INT>=33&&!original.getSettings().isAlgorithmicDarkeningAllowed())throw new AssertionError("Independent site darkening not enabled");
            });
            awaitValue("window.comfortTwoMarker","54");
            extraReport+="ROWSER_COMFORT_TWO_PASS bottom_address=PASS tab_strip=PASS state=PASS\n";
        }finally{
            runOnMainSync(()->{try{if(extra[0]!=0)apply.invoke(activity,cmd.invoke(activity,"close",extra[0],""),false);webTheme.invoke(activity,1);compact.invoke(activity,false);bottom.invoke(activity,false);}catch(Exception e){throw new AssertionError(e);}});
        }
    }
    private void compactLimitAcceptance()throws Exception{
        java.lang.reflect.Method cmd=activity.getClass().getDeclaredMethod("command",String.class,int.class,String.class);cmd.setAccessible(true);
        java.lang.reflect.Method apply=activity.getClass().getDeclaredMethod("apply",JSONObject.class,boolean.class);apply.setAccessible(true);
        java.lang.reflect.Method compact=activity.getClass().getDeclaredMethod("setCompactTabs",boolean.class);compact.setAccessible(true);
        java.lang.reflect.Method mode=activity.getClass().getDeclaredMethod("setPerformanceMode",int.class);mode.setAccessible(true);
        java.lang.reflect.Method open=activity.getClass().getDeclaredMethod("openBackground",String.class);open.setAccessible(true);
        final WebView original=web;
        final java.util.ArrayList<Integer> added=new java.util.ArrayList<>();
        final int[] start={0};
        try{
            runOnMainSync(()->{try{
                JSONObject before=(JSONObject)cmd.invoke(activity,"state",0,"");start[0]=before.getJSONArray("tabs").length();
                if(before.getInt("max_tabs")!=50)throw new AssertionError("Unexpected Rust tab limit");
                mode.invoke(activity,1);compact.invoke(activity,true);
                View strip=activity.findViewById(0x1020110);
                if(start[0]==1&&(strip==null||strip.getVisibility()!=View.GONE))throw new AssertionError("Strip visible for one tab");
                for(int i=start[0];i<50;i++){
                    open.invoke(activity,FIXTURE+"next.html?many="+i);
                    JSONObject state=(JSONObject)cmd.invoke(activity,"state",0,"");
                    added.add(state.getJSONArray("tabs").getJSONObject(i).getInt("id"));
                    if(state.getJSONArray("tabs").length()!=i+1)throw new AssertionError("Tab creation failed");
                }
                JSONObject full=(JSONObject)cmd.invoke(activity,"state",0,"");
                if(full.getJSONArray("tabs").length()!=50||activity.findViewById(0x1020103)!=original)throw new AssertionError("50 tabs or active page not retained");
                if(((JSONObject)cmd.invoke(activity,"new",0,"")).isNull("error"))throw new AssertionError("Tab cap exceeded");
                if(strip.getVisibility()!=View.VISIBLE)throw new AssertionError("Strip hidden with multiple tabs");
            }catch(Exception e){throw new AssertionError(e);}});
            if(residentViews()!=1)throw new Exception("Metadata tabs allocated additional WebViews");
        }finally{
            runOnMainSync(()->{try{
                for(Integer id:added)apply.invoke(activity,cmd.invoke(activity,"close",id,""),false);
                View strip=activity.findViewById(0x1020110);
                if(start[0]==1&&strip!=null&&strip.getVisibility()!=View.GONE)throw new AssertionError("Strip remained visible after closing tabs");
                compact.invoke(activity,false);mode.invoke(activity,0);web=activity.findViewById(0x1020103);
            }catch(Exception e){throw new AssertionError(e);}});
        }
        extraReport+="ROWSER_COMPACT_LIMIT_PASS tabs=50 resident=1 visibility=PASS\n";
    }
    private void widgetsAcceptance()throws Exception{
        Class<?> widgets=Class.forName("org.rowser.compat.RustyWidgets",true,activity.getClassLoader());
        java.lang.reflect.Method snapshot=widgets.getDeclaredMethod("snapshot",Context.class,int.class);snapshot.setAccessible(true);
        java.lang.reflect.Method render=widgets.getDeclaredMethod("render",Context.class,int.class,int.class);render.setAccessible(true);
        java.lang.reflect.Method resolve=widgets.getDeclaredMethod("resolveLink",Context.class,Intent.class);resolve.setAccessible(true);
        java.lang.reflect.Method handle=activity.getClass().getDeclaredMethod("handleWidgetIntent",Intent.class);handle.setAccessible(true);
        android.content.SharedPreferences prefs=activity.getPreferences(Context.MODE_PRIVATE);
        String old=prefs.getString("bookmarks",null);
        try{
            JSONArray rows=new JSONArray();
            for(int i=0;i<100;i++){JSONObject row=new JSONObject();row.put("title","Widget "+i);row.put("url",FIXTURE+"next.html?widget="+i);rows.put(row);}
            prefs.edit().putString("bookmarks",rows.toString()).commit();
            java.util.List<?> data=(java.util.List<?>)snapshot.invoke(null,activity,2);
            if(data.size()!=100||((java.util.List<?>)snapshot.invoke(null,activity,3)).size()!=100)throw new Exception("Bookmarks widget truncated");
            Object first=data.get(0);java.lang.reflect.Field key=first.getClass().getDeclaredField("key");key.setAccessible(true);
            Intent click=new Intent("org.rowser.compat.widget.LINK").putExtra("widget_kind",2).putExtra("widget_key",(String)key.get(first));
            if(!(FIXTURE+"next.html?widget=0").equals(resolve.invoke(null,activity,click)))throw new Exception("Widget click did not resolve saved URL");
            click.putExtra("widget_key","invalid");
            if(resolve.invoke(null,activity,click)!=null)throw new Exception("Widget accepted stale or invalid key");
            click.putExtra("widget_key",(String)key.get(first));
            final int count=residentViews();
            runOnMainSync(()->{try{
                for(int kind=0;kind<4;kind++){
                    android.widget.RemoteViews rv=(android.widget.RemoteViews)render.invoke(null,activity,4200+kind,kind);
                    if(rv==null)throw new AssertionError("Widget layout missing");
                    android.os.Parcel parcel=android.os.Parcel.obtain();
                    try{rv.writeToParcel(parcel,0);if(parcel.dataSize()>900000)throw new AssertionError("Widget binder payload too large");}finally{parcel.recycle();}
                    if(kind==0){
                        View root=rv.apply(activity,new android.widget.FrameLayout(activity));
                        int width=(int)(320*activity.getResources().getDisplayMetrics().density);
                        int height=(int)(96*activity.getResources().getDisplayMetrics().density);
                        root.measure(View.MeasureSpec.makeMeasureSpec(width,View.MeasureSpec.EXACTLY),View.MeasureSpec.makeMeasureSpec(height,View.MeasureSpec.EXACTLY));
                        root.layout(0,0,width,height);
                        int barId=activity.getResources().getIdentifier("widget_search_bar","id",activity.getPackageName());
                        View bar=root.findViewById(barId);
                        if(bar==null||Math.abs(bar.getHeight()-46*activity.getResources().getDisplayMetrics().density)>2)throw new AssertionError("Search bar expanded to host height");
                    }
                }
            }catch(Exception e){throw new AssertionError(e);}});
            if(residentViews()!=count)throw new Exception("Rendering widgets allocated WebView");
            runOnMainSync(()->{try{handle.invoke(activity,click);web=activity.findViewById(0x1020103);}catch(Exception e){throw new AssertionError(e);}});
            awaitValue("location.search","\"?widget=0\"");
            runOnMainSync(()->{try{
                handle.invoke(activity,new Intent("org.rowser.compat.widget.SEARCH"));
                EditText address=activity.findViewById(0x1020101);
                if(!address.hasFocus()||address.length()!=0)throw new AssertionError("Widget search did not focus empty address");
                ((android.view.inputmethod.InputMethodManager)activity.getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(address.getWindowToken(),0);
                address.clearFocus();web.requestFocus();
            }catch(Exception e){throw new AssertionError(e);}});
            extraReport+="ROWSER_WIDGETS_PASS four_layouts=PASS thin_search=PASS compact_list=PASS bookmarks=100 click=PASS search=PASS no_extra_webview=PASS\n";
        }finally{
            android.content.SharedPreferences.Editor restore=prefs.edit();if(old==null)restore.remove("bookmarks");else restore.putString("bookmarks",old);restore.commit();
        }
    }
    private android.webkit.WebResourceRequest adRequest(String url,boolean main){
        return new android.webkit.WebResourceRequest(){
            public android.net.Uri getUrl(){return android.net.Uri.parse(url);}
            public boolean isForMainFrame(){return main;}
            public boolean isRedirect(){return false;}
            public boolean hasGesture(){return false;}
            public String getMethod(){return "GET";}
            public java.util.Map<String,String> getRequestHeaders(){return java.util.Collections.emptyMap();}
        };
    }
    private void adBlockAcceptance()throws Exception{
        java.lang.reflect.Method mode=activity.getClass().getDeclaredMethod("setAdMode",int.class);mode.setAccessible(true);
        java.lang.reflect.Method except=activity.getClass().getDeclaredMethod("setAdException",String.class,boolean.class);except.setAccessible(true);
        java.lang.reflect.Method cosmetic=activity.getClass().getDeclaredMethod("setCosmeticAds",boolean.class);cosmetic.setAccessible(true);
        String url=FIXTURE+"next.html?adblock";
        navigate(url);runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("location.search","\"?adblock\"");awaitValue("document.readyState","\"complete\"");
        final android.webkit.WebViewClient[] client={null};
        runOnMainSync(()->{try{mode.invoke(activity,1);except.invoke(activity,url,false);client[0]=web.getWebViewClient();}catch(Exception e){throw new AssertionError(e);}});
        String ad="https://pagead2.googlesyndication.com/pagead/x",tracker="https://www.google-analytics.com/collect";
        try{
            android.webkit.WebResourceResponse blocked=client[0].shouldInterceptRequest(web,adRequest(ad,false));
            if(blocked==null||blocked.getStatusCode()!=204)throw new Exception("Ad request not blocked");
            if(client[0].shouldInterceptRequest(web,adRequest(ad,true))!=null||client[0].shouldInterceptRequest(web,adRequest(tracker,false))!=null)throw new Exception("Main frame or optional tracker wrongly blocked");
            runOnMainSync(()->{try{mode.invoke(activity,2);}catch(Exception e){throw new AssertionError(e);}});
            if(client[0].shouldInterceptRequest(web,adRequest(tracker,false))==null||client[0].shouldInterceptRequest(web,adRequest("https://example.org/ads/banner",false))!=null)throw new Exception("Strict filter or false positive");
            runOnMainSync(()->{try{except.invoke(activity,url,true);}catch(Exception e){throw new AssertionError(e);}});
            if(client[0].shouldInterceptRequest(web,adRequest(ad,false))!=null)throw new Exception("Site exception not honored");
            runOnMainSync(()->{try{except.invoke(activity,url,false);mode.invoke(activity,0);}catch(Exception e){throw new AssertionError(e);}});
            if(client[0].shouldInterceptRequest(web,adRequest(ad,false))!=null)throw new Exception("Disabled filter still blocks");
            evaluate("var a=document.createElement('ins');a.className='adsbygoogle';a.id='rustyAdProbe';document.body.appendChild(a);true");
            runOnMainSync(()->{try{mode.invoke(activity,1);cosmetic.invoke(activity,true);}catch(Exception e){throw new AssertionError(e);}});
            awaitValue("getComputedStyle(document.getElementById('rustyAdProbe')).display","\"none\"");
            runOnMainSync(()->{try{cosmetic.invoke(activity,false);}catch(Exception e){throw new AssertionError(e);}});
            awaitValue("document.getElementById('__rusty_adblock_style')===null","true");
            extraReport+="ROWSER_ADBLOCK2_PASS network_callback=PASS strict=PASS exceptions=PASS cosmetic=PASS main_frame=PASS\n";
        }finally{
            runOnMainSync(()->{try{except.invoke(activity,url,false);mode.invoke(activity,1);cosmetic.invoke(activity,false);}catch(Exception e){throw new AssertionError(e);}});
        }
    }
    private void nativeTurboAcceptance()throws Exception{
        java.lang.reflect.Field flag=activity.getClass().getDeclaredField("nativeHistoryEnabled");flag.setAccessible(true);
        java.lang.reflect.Field reserve=activity.getClass().getDeclaredField("nativeHistoryReserved");reserve.setAccessible(true);
        java.lang.reflect.Field budget=activity.getClass().getDeclaredField("liveBudget");budget.setAccessible(true);
        java.lang.reflect.Method mode=activity.getClass().getDeclaredMethod("setPerformanceMode",int.class);mode.setAccessible(true);
        java.lang.reflect.Method sample=activity.getClass().getDeclaredMethod("applyMemorySample",int.class,int.class,int.class,int.class,boolean.class);sample.setAccessible(true);
        navigate(FIXTURE+"turbo-probe.html?step=1");runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("location.search","\"?step=1\"");awaitValue("document.readyState","\"complete\"");
        try{
            runOnMainSync(()->{try{
                flag.setBoolean(activity,true);mode.invoke(activity,2);
                sample.invoke(activity,4096,128,100,8192,false);sample.invoke(activity,4096,128,100,8192,false);
            }catch(Exception e){throw new AssertionError(e);}});
            int slots=reserve.getInt(activity);
            if(slots==0){extraReport+="ROWSER_NATIVE_TURBO_UNSUPPORTED bounded_provider=SKIP\n";return;}
            if(slots>2||residentViews()+slots>budget.getInt(activity))throw new Exception("Native history exceeds shared budget");
            final WebView first=web;
            evaluate("window.turboMarker=55;true");
            navigate(FIXTURE+"turbo-probe.html?step=2");runOnMainSync(()->web=activity.findViewById(0x1020103));
            awaitValue("location.search","\"?step=2\"");awaitValue("document.readyState","\"complete\"");
            if(web!=first)throw new Exception("Native navigation allocated another WebView");
            long started=SystemClock.elapsedRealtime();
            sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);
            awaitValue("location.search","\"?step=1\"");
            String marker=evaluate("window.turboMarker||0");
            long elapsed=SystemClock.elapsedRealtime()-started;
            runOnMainSync(()->{try{sample.invoke(activity,140,128,100,8192,true);}catch(Exception e){throw new AssertionError(e);}});
            if(reserve.getInt(activity)!=0||residentViews()!=1)throw new Exception("Pressure did not disable native history");
            extraReport+="ROWSER_NATIVE_TURBO_PASS shared_budget=PASS same_renderer=PASS pressure=PASS bfcache_hit="+("55".equals(marker))+" back_ms="+elapsed+"\n";
        }finally{
            runOnMainSync(()->{try{flag.setBoolean(activity,false);sample.invoke(activity,4096,128,100,8192,false);mode.invoke(activity,0);}catch(Exception e){throw new AssertionError(e);}});
        }
    }
    private void comfortAcceptance()throws Exception{
        java.lang.reflect.Method theme=activity.getClass().getDeclaredMethod("applyTheme",int.class);theme.setAccessible(true);
        navigate(FIXTURE+"next.html?comfort");runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("location.search","\"?comfort\"");awaitValue("document.readyState","\"complete\"");
        final WebView original=web;evaluate("window.comfortMarker=53;true");
        android.content.SharedPreferences prefs=activity.getPreferences(android.content.Context.MODE_PRIVATE);
        for(int choice:new int[]{2,3,1,0}){
            runOnMainSync(()->{try{theme.invoke(activity,choice);}catch(Exception e){throw new AssertionError(e);}});
            if(prefs.getInt("theme_mode",-1)!=choice)throw new Exception("Theme preference not saved");
            runOnMainSync(()->{if(activity.findViewById(0x1020103)!=original)throw new AssertionError("Theme recreated WebView");});
            awaitValue("window.comfortMarker","53");
        }
        extraReport+="ROWSER_COMFORT_PASS theme_preferences=PASS retained_renderer=PASS page_state=PASS\n";
    }
    private void settingsAcceptance()throws Exception{
        tapMenuItem("Стартовая страница");tapText("Экспресс-панель");
        java.lang.reflect.Field parent=activity.getClass().getDeclaredField("settingsRoot");parent.setAccessible(true);
        runOnMainSync(()->{try{AlertDialog d=(AlertDialog)parent.get(activity);if(d==null||!d.isShowing())throw new AssertionError("Settings closed after option");}catch(IllegalAccessException e){throw new AssertionError(e);}});
        tapToolbar(0x1020104);awaitVisible(0x102010c);
        tapMenuItem("Стартовая страница");tapText("Google");
        tapToolbar(0x1020104);awaitVisible(0x1020103);
        runOnMainSync(()->web=activity.findViewById(0x1020103));
        tapMenuItem("Поисковик по умолчанию");tapText("DuckDuckGo");
        // Verify preferences through the actual activity, without a public search dependency.
        android.content.SharedPreferences prefs=activity.getPreferences(android.content.Context.MODE_PRIVATE);
        if(prefs.getInt("search_engine",-1)!=2)throw new Exception("Search preference not saved");
        tapMenuItem("Поисковик по умолчанию");tapText("Google");
        tapMenuItem("При запуске");tapText("Экспресс-панель");
        if(prefs.getInt("startup_mode",-1)!=2)throw new Exception("Startup preference not saved");
        tapMenuItem("При запуске");tapText("Последняя вкладка и восстановление сессии");
        tapMenuItem("Вкладки и быстрый доступ");tapText("Не переключаться на открытые вкладки");
        if(prefs.getBoolean("reuse_tabs",true))throw new Exception("Reuse preference not saved");
    }
    private void energyAcceptance()throws Exception{
        // Same local fixture, unique image URLs: never count a warm-cache image as a saving.
        navigate(FIXTURE+"speed.html?normal");awaitValue("document.title","\"Rowser speed\"");
        awaitValue("document.getElementById('photo').naturalWidth","256");
        awaitValue("document.getElementById('embedded').naturalWidth","16");
        awaitValue("document.readyState","\"complete\"");
        String normal=evaluate("JSON.stringify({load:Math.round(performance.getEntriesByType('navigation')[0].loadEventEnd),imageBytes:performance.getEntriesByType('resource').filter(r=>r.name.includes('speed-image.png')).reduce((n,r)=>n+r.transferSize,0)})");
        tapMenuItem("Аккумулятор и загрузка");tapText("Экономия аккумулятора в фоне");tapText("Без изображений (экономия трафика)");tapText("Применить");tapText("Включить");
        boolean[] blocked={false};runOnMainSync(()->blocked[0]=web.getSettings().getBlockNetworkImage()&&!web.getSettings().getLoadsImagesAutomatically());
        if(!blocked[0])throw new Exception("Light loading not applied");
        navigate(FIXTURE+"speed.html?light");awaitValue("location.search","\"?light\"");
        awaitValue("document.title","\"Rowser speed\"");awaitValue("document.readyState","\"complete\"");
        awaitValue("document.getElementById('photo').naturalWidth","0");
        awaitValue("document.getElementById('embedded').naturalWidth","0");
        awaitValue("document.getElementById('js').textContent","\"ready\"");
        String light=evaluate("JSON.stringify({load:Math.round(performance.getEntriesByType('navigation')[0].loadEventEnd),imageBytes:performance.getEntriesByType('resource').filter(r=>r.name.includes('speed-image.png')).reduce((n,r)=>n+r.transferSize,0)})");
        // Exercise real activity stop/start instead of manually calling lifecycle callbacks.
        shellCommand("input keyevent 3");waitTimers(true);
        shellCommand("am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -f 0x10200000 -n org.rowser.compat/.MainActivity");waitTimers(false);
        if(activity.isDestroyed())throw new Exception("Activity unexpectedly recreated during resume");
        awaitValue("document.getElementById('js').textContent","\"ready\"");
        evaluate("window.resumedTick=0;setTimeout(()=>window.resumedTick=1,100);true;");
        awaitValue("window.resumedTick","1");
        // The app may resume with the chrome hidden. A real upward-page gesture reveals it.
        revealToolbarIfNeeded();
        tapMenuItem("Показать изображения");awaitValue("document.getElementById('photo').naturalWidth","256");
        awaitValue("document.getElementById('embedded').naturalWidth","16");
        tapMenuItem("Аккумулятор и загрузка");tapText("Экономия аккумулятора в фоне");tapText("Применить");
        energyReport="ROWSER_ENERGY timers_stop_resume=PASS normal="+normal+" light="+light;
        System.out.println(energyReport);
    }
    private void awaitScroll(int expected)throws Exception{
        long deadline=SystemClock.elapsedRealtime()+8000;
        int[] actual={-1};
        while(SystemClock.elapsedRealtime()<deadline){
            runOnMainSync(()->actual[0]=web.getScrollY());
            if(Math.abs(actual[0]-expected)<=3)return;
            SystemClock.sleep(120);
        }
        throw new Exception("Scroll not restored: expected "+expected+" got "+actual[0]);
    }
    private void scrollAcceptance()throws Exception{
        java.lang.reflect.Method mode=activity.getClass().getDeclaredMethod("setPerformanceMode",int.class);mode.setAccessible(true);
        java.lang.reflect.Method cmd=activity.getClass().getDeclaredMethod("command",String.class,int.class,String.class);cmd.setAccessible(true);
        java.lang.reflect.Method apply=activity.getClass().getDeclaredMethod("apply",JSONObject.class,boolean.class);apply.setAccessible(true);
        String a=FIXTURE+"scroll-probe.html?tab=one",b=FIXTURE+"scroll-probe.html?tab=two";
        runOnMainSync(()->{try{mode.invoke(activity,1);}catch(Exception e){throw new AssertionError(e);}});
        navigate(a);runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("location.href",JSONObject.quote(a));awaitValue("document.readyState","\"complete\"");
        final WebView first=web;
        runOnMainSync(()->web.scrollTo(0,700));awaitScroll(700);
        navigate(FIXTURE+"next.html?scroll=back");awaitValue("document.title","\"Rowser next\"");
        sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();
        runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("location.href",JSONObject.quote(a));awaitScroll(700);
        final int[] ids=new int[2];
        runOnMainSync(()->{try{
            ids[0]=((JSONObject)cmd.invoke(activity,"state",0,"")).getInt("active");
            JSONObject state=(JSONObject)cmd.invoke(activity,"open_link",0,b);
            ids[1]=state.getInt("active");apply.invoke(activity,state,true);
            web=activity.findViewById(0x1020103);
        }catch(Exception e){throw new AssertionError(e);}});
        if(ids[0]==ids[1]||web==first)throw new Exception("Expected distinct new tab");
        awaitValue("location.href",JSONObject.quote(b));awaitValue("document.readyState","\"complete\"");
        runOnMainSync(()->web.scrollTo(0,1300));awaitScroll(1300);
        runOnMainSync(()->{try{apply.invoke(activity,cmd.invoke(activity,"select",ids[0],""),false);web=activity.findViewById(0x1020103);}catch(Exception e){throw new AssertionError(e);}});
        if(web==first||residentViews()!=1)throw new Exception("Evicted tab was not recreated under memory saver");
        awaitValue("location.href",JSONObject.quote(a));awaitScroll(700);
        runOnMainSync(()->{try{apply.invoke(activity,cmd.invoke(activity,"select",ids[1],""),false);web=activity.findViewById(0x1020103);}catch(Exception e){throw new AssertionError(e);}});
        awaitValue("location.href",JSONObject.quote(b));awaitScroll(1300);
        runOnMainSync(()->{try{
            apply.invoke(activity,cmd.invoke(activity,"close",ids[1],""),false);
            mode.invoke(activity,0);web=activity.findViewById(0x1020103);
        }catch(Exception e){throw new AssertionError(e);}});
        awaitValue("location.href",JSONObject.quote(a));awaitScroll(700);
        extraReport+="ROWSER_SCROLL_PASS back=PASS evicted_tabs=PASS distinct_positions=PASS resident=1\n";
    }
    private void sameOriginAcceptance()throws Exception{
        // Isolate navigation performance from the accessibility menu test.
        java.lang.reflect.Method mode=activity.getClass().getDeclaredMethod("setPerformanceMode",int.class);mode.setAccessible(true);
        String firstUrl=FIXTURE+"nav-probe.html?step=1",secondUrl=FIXTURE+"nav-probe.html?step=2";
        navigate(firstUrl);awaitValue("location.href",JSONObject.quote(firstUrl));awaitValue("document.readyState","\"complete\"");
        final WebView first=web;
        String version=evaluate("window.sharedAssetVersion");
        if(version==null||!version.matches("[0-9]+"))throw new Exception("Shared asset not loaded: "+version);
        evaluate("sessionStorage.setItem('nav-probe','preserved');true");
        runOnMainSync(()->{try{mode.invoke(activity,2);}catch(Exception e){throw new AssertionError(e);}});
        try{
            long start=SystemClock.elapsedRealtime();
            tapElement("document.getElementById('next')");
            runOnMainSync(()->web=activity.findViewById(0x1020103));
            if(web!=first)throw new Exception("Same-origin click replaced the renderer");
            awaitValue("location.href",JSONObject.quote(secondUrl));awaitValue("document.readyState","\"complete\"");
            long elapsed=SystemClock.elapsedRealtime()-start;
            awaitValue("sessionStorage.getItem('nav-probe')","\"preserved\"");
            awaitValue("document.referrer",JSONObject.quote(firstUrl));
            awaitValue("window.sharedAssetVersion",version);
            String timing=evaluate("JSON.stringify({navigation:performance.getEntriesByType('navigation')[0]?.domContentLoadedEventEnd,asset:performance.getEntriesByType('resource').find(r=>r.name.endsWith('nav-shared.js'))?.transferSize})");
            sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();
            runOnMainSync(()->web=activity.findViewById(0x1020103));
            if(web!=first)throw new Exception("Same-origin Back replaced renderer");
            awaitValue("location.href",JSONObject.quote(firstUrl));
            extraReport+="ROWSER_SAME_ORIGIN_PASS renderer=PASS session=PASS referrer=PASS shared_cache=PASS wait_ms="+elapsed+" timings="+timing+"\n";
        }finally{
            runOnMainSync(()->{try{mode.invoke(activity,0);}catch(Exception e){throw new AssertionError(e);}});
        }
    }
    private void smartMemoryAcceptance()throws Exception{
        java.lang.reflect.Method mode=activity.getClass().getDeclaredMethod("setPerformanceMode",int.class);mode.setAccessible(true);
        java.lang.reflect.Method sample=activity.getClass().getDeclaredMethod("applyMemorySample",int.class,int.class,int.class,int.class,boolean.class);sample.setAccessible(true);
        java.lang.reflect.Field budget=activity.getClass().getDeclaredField("liveBudget");budget.setAccessible(true);
        runOnMainSync(()->{try{
            mode.invoke(activity,2);
            sample.invoke(activity,4096,128,100,8192,false);
            sample.invoke(activity,4096,128,100,8192,false);
        }catch(Exception e){throw new AssertionError(e);}});
        for(int i=0;i<5;i++){
            String url=FIXTURE+"next.html?smart="+i;
            navigate(url);runOnMainSync(()->web=activity.findViewById(0x1020103));
            awaitValue("location.href",JSONObject.quote(url));awaitValue("document.readyState","\"complete\"");
        }
        final WebView foreground=web;
        evaluate("window.memoryMarker=42;true");
        long before=android.os.Debug.getPss();
        int resident=residentViews(),cap=budget.getInt(activity);
        if(resident>cap||resident<1)throw new Exception("Resident cap violated: "+resident+"/"+cap);
        runOnMainSync(()->{try{sample.invoke(activity,140,128,100,8192,true);}catch(Exception e){throw new AssertionError(e);}});
        if(residentViews()!=1||budget.getInt(activity)!=1)throw new Exception("Pressure did not reduce resident views to one");
        runOnMainSync(()->{if(activity.findViewById(0x1020103)!=foreground)throw new AssertionError("Foreground evicted");});
        awaitValue("window.memoryMarker","42");
        runOnMainSync(()->{try{sample.invoke(activity,4096,128,100,8192,false);}catch(Exception e){throw new AssertionError(e);}});
        if(budget.getInt(activity)!=1)throw new Exception("Budget grew without hysteresis");
        runOnMainSync(()->{try{sample.invoke(activity,4096,128,100,8192,false);}catch(Exception e){throw new AssertionError(e);}});
        if(budget.getInt(activity)!=2||residentViews()!=1)throw new Exception("Budget recovery eagerly loaded pages or failed");
        extraReport+="ROWSER_SMART_MEMORY_PASS resident_before="+resident+" cap_before="+cap+" resident_after=1 main_pss_kib_before="+before+" main_pss_kib_after="+android.os.Debug.getPss()+"\n";
        runOnMainSync(()->{try{mode.invoke(activity,0);}catch(Exception e){throw new AssertionError(e);}});
    }
    private void speedAcceptance()throws Exception{
        tapMenuItem("Производительность");tapText("Скорость — сохранять вкладки и недавние страницы");tapText("Включить");
        String a=FIXTURE+"index.html?live=1",b=FIXTURE+"next.html?live=1";
        navigate(a);runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("document.title","\"Rowser fixture\"");awaitValue("document.readyState","\"complete\"");
        final WebView first=web;
        evaluate("window.rowserLive='preserved';document.getElementById('q').value='live form';true");
        navigate(b);runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("document.title","\"Rowser next\"");awaitValue("document.readyState","\"complete\"");
        final WebView second=web;
        if(first==second)throw new Exception("Speed mode did not park first document");
        evaluate("window.rowserLive='second';true");
        sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();runOnMainSync(()->web=activity.findViewById(0x1020103));
        if(web!=first)throw new Exception("Back did not restore live WebView");
        awaitValue("window.rowserLive","\"preserved\"");awaitValue("document.getElementById('q').value","\"live form\"");
        tapMenuItem("Вперёд");runOnMainSync(()->web=activity.findViewById(0x1020103));
        if(web!=second)throw new Exception("Forward did not restore live WebView");
        awaitValue("window.rowserLive","\"second\"");
        navigate(a);runOnMainSync(()->web=activity.findViewById(0x1020103));
        if(web!=first)throw new Exception("Recent address did not reuse live document");
        awaitValue("window.rowserLive","\"preserved\"");
        // Back twice through duplicate history entries must find the same resident page.
        sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();
        runOnMainSync(()->web=activity.findViewById(0x1020103));
        if(web!=second)throw new Exception("Back after recent reuse replaced second page");
        awaitValue("window.rowserLive","\"second\"");
        sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();
        runOnMainSync(()->web=activity.findViewById(0x1020103));
        if(web!=first)throw new Exception("Duplicate history did not reuse live page");
        awaitValue("window.rowserLive","\"preserved\"");
        // Navigating a different branch must retain the old forward document.
        String c=FIXTURE+"next.html?live=branch";
        navigate(c);runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("location.href",JSONObject.quote(c));
        navigate(b);runOnMainSync(()->web=activity.findViewById(0x1020103));
        if(web!=second)throw new Exception("Discarded forward branch evicted live page");
        awaitValue("window.rowserLive","\"second\"");
        navigate(a);runOnMainSync(()->web=activity.findViewById(0x1020103));
        if(web!=first)throw new Exception("Recent page was not retained");
        awaitValue("window.rowserLive","\"preserved\"");
        tapMenuItem("Производительность");tapText("Быстрый режим — сохранять загруженные вкладки");
        runOnMainSync(()->{if(activity.findViewById(0x1020103)!=first)throw new AssertionError("Mode switch replaced current document");});
        if(residentViews()>2)throw new Exception("Leaving speed mode did not release parked pages");
        System.out.println("ROWSER_SPEED_PASS live_back_forward_address form_state");
    }
    private void performanceAcceptance()throws Exception{
        // At least the two previously exercised tabs exist. Compare retained WebViews,
        // not an asserted RAM reduction (Chromium may share renderer processes).
        int before=residentViews();long beforePss=android.os.Debug.getPss();
        if(before<2)throw new Exception("Expected two resident views before memory mode: "+before);
        tapMenuItem("Производительность");tapText("Экономия памяти — только активная вкладка");
        tapText("Включить");
        long deadline=SystemClock.elapsedRealtime()+5000;
        while(residentViews()!=1&&SystemClock.elapsedRealtime()<deadline)SystemClock.sleep(150);
        int after=residentViews();if(after!=1)throw new Exception("Memory mode retained "+after+" WebViews");
        SystemClock.sleep(500);long afterPss=android.os.Debug.getPss();
        awaitValue("document.title","\"Rowser images\"");
        tapToolbar(0x1020106);tapText("Rowser fixture");
        runOnMainSync(()->web=activity.findViewById(0x1020103));
        awaitValue("location.href",JSONObject.quote(FIXTURE+"index.html"));
        awaitValue("document.title","\"Rowser fixture\"");
        if(residentViews()!=1)throw new Exception("Memory budget not enforced after switching");
        long start=SystemClock.elapsedRealtime();
        navigate(FIXTURE+"next.html");awaitValue("document.title","\"Rowser next\"");
        awaitValue("document.readyState","\"complete\"");
        long elapsed=SystemClock.elapsedRealtime()-start;
        String navigation=evaluate("(function(){let n=performance.getEntriesByType('navigation')[0];return n?Math.round(n.domContentLoadedEventEnd):null;})()");
        performanceReport="ROWSER_PERF resident_before="+before+" resident_after="+after+" app_pss_kib_before="+beforePss+" app_pss_kib_after="+afterPss+" fixture_wait_ms="+elapsed+" dom_content_loaded_ms="+navigation;
        System.out.println(performanceReport);
        tapMenuItem("Производительность");tapText("Быстрый режим — сохранять загруженные вкладки");
    }
    private String history(){
        String[] result={""};
        runOnMainSync(()->{
            WebBackForwardList h=web.copyBackForwardList();
            StringBuilder sb=new StringBuilder("index=").append(h.getCurrentIndex()).append(" size=").append(h.getSize());
            for(int i=0;i<h.getSize();i++)sb.append(" [").append(i).append("] ").append(h.getItemAtIndex(i).getUrl());
            result[0]=sb.toString();
        });return result[0];
    }
    private void localAcceptance()throws Exception{
        // Regression: Android JSONObject.quote escapes slashes, Chromium may not.
        // Compare parsed JSON string values, never serialized spellings.
        if(!new JSONTokener(JSONObject.quote(FIXTURE+"next.html")).nextValue().equals(
                new JSONTokener("\""+FIXTURE+"next.html\"").nextValue()))
            throw new Exception("JSON comparison regression");
        navigate(FIXTURE+"index.html");
        awaitValue("document.getElementById('r')?.textContent","\"2,4,6\"");
        awaitValue("getComputedStyle(document.getElementById('r')).color","\"rgb(12, 34, 56)\"");
        awaitValue("localStorage.getItem('rowser-fixture')","\"ready\"");
        awaitValue("document.readyState","\"complete\"");
        // Test the same result-link detector used against Google before going online.
        JSONObject direct=json(findLinkScript("example.com"));
        JSONObject redirected=json(findLinkScript("rust-lang.org"));
        JSONObject gotoResult=json(findLinkScript("wikipedia.org"));
        JSONObject opaque=json(findLinkScript("mit.edu"));
        if(!"https://example.com/".equals(direct.optString("destination"))||
           !"https://www.rust-lang.org/".equals(redirected.optString("destination"))||
           !"https://ru.wikipedia.org/wiki/Википедия".equals(java.net.URLDecoder.decode(gotoResult.optString("destination"),"UTF-8"))||
           !"https://web.mit.edu/".equals(opaque.optString("destination"))||!opaque.optString("anchor").contains("/goto?url=opaque-token")||
           !json(findLinkScript("not-a-result.invalid")).optString("destination").isEmpty())
            throw new Exception("Result detector regression: "+direct+" / "+redirected);
        tapElement("document.getElementById('next')");
        awaitValue("location.href",JSONObject.quote(FIXTURE+"next.html"));
        awaitValue("document.title","\"Rowser next\"");
        awaitValue("document.readyState","\"complete\"");
        System.out.println("ROWSER_HISTORY before back "+history());
        sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();
        awaitValue("location.href",JSONObject.quote(FIXTURE+"index.html"));
        awaitValue("document.title","\"Rowser fixture\"");
        tapMenuItem("Вперёд");
        awaitValue("location.href",JSONObject.quote(FIXTURE+"next.html"));
        awaitValue("document.title","\"Rowser next\"");
        sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();
        awaitValue("location.href",JSONObject.quote(FIXTURE+"index.html"));
        awaitValue("document.title","\"Rowser fixture\"");
        awaitValue("localStorage.getItem('rowser-fixture')","\"ready\"");
        evaluate("(function(){document.getElementById('q').value='Википедия & Rust +';return true;})()");
        tapElement("document.getElementById('go')");
        awaitValue("new URLSearchParams(location.search).get('q')","\"Википедия & Rust +\"");
        awaitValue("document.title","\"Rowser next\"");
        // Verify the tab switcher is accessible and dismissing it leaves the page intact.
        tapToolbar(0x1020106);
        boolean found=false;
        for(int i=0;i<20;i++){
            android.view.accessibility.AccessibilityNodeInfo root=getUiAutomation().getRootInActiveWindow();
            if(root!=null&&!root.findAccessibilityNodeInfosByText("Вкладки · 1").isEmpty()){found=true;break;}
            SystemClock.sleep(150);
        }
        if(!found)throw new Exception("Tab switcher did not open");
        sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();
        awaitValue("document.title","\"Rowser next\"");
        // Test the real long-press action: background navigation must finish before selection.
        navigate(FIXTURE+"index.html");awaitValue("document.title","\"Rowser fixture\"");
        pressElement("document.getElementById('next')",1000);
        tapText("Открыть в новой вкладке");
        awaitValue("location.href",JSONObject.quote(FIXTURE+"index.html"));
        final WebView original=web;final WebView[] background={null};
        runOnMainSync(()->{
            android.view.View v=activity.findViewById(0x1020106);
            if(!"Вкладки: 2".contentEquals(v.getContentDescription()))throw new AssertionError("Background tab count");
            android.view.ViewGroup container=(android.view.ViewGroup)web.getParent();
            for(int i=0;i<container.getChildCount();i++){
                View child=container.getChildAt(i);
                if(child instanceof WebView&&child!=original)background[0]=(WebView)child;
            }
            if(background[0]==null||background[0].getVisibility()==View.VISIBLE)throw new AssertionError("No hidden background WebView");
        });
        long backgroundDeadline=SystemClock.elapsedRealtime()+15000;boolean ready=false;
        while(SystemClock.elapsedRealtime()<backgroundDeadline){
            boolean[] loaded={false};
            runOnMainSync(()->loaded[0]="Rowser next".equals(background[0].getTitle())&&background[0].getProgress()==100);
            if(loaded[0]){ready=true;break;}SystemClock.sleep(200);
        }
        if(!ready)throw new Exception("Background navigation did not complete");
        awaitValue("location.href",JSONObject.quote(FIXTURE+"index.html"));
        tapToolbar(0x1020106);
        tapText("Rowser next");
        runOnMainSync(()->{
            web=activity.findViewById(0x1020103);
            if(web!=background[0])throw new AssertionError("Preloaded WebView was not reused");
            if(web.canGoBack())throw new AssertionError("New tab unexpectedly has history");
            activity.onBackPressed();
            if(activity.isFinishing()||activity.findViewById(0x1020103)!=web)throw new AssertionError("Back left the browser");
        });
        awaitValue("location.href",JSONObject.quote(FIXTURE+"next.html"));
        awaitValue("document.title","\"Rowser next\"");
        awaitValue("document.readyState","\"complete\"");
        awaitValue("document.body.innerText.includes('navigation')","true");
        tapMenuItem("Найти на странице");
        awaitVisible(0x1020108);
        runOnMainSync(()->{EditText input=activity.findViewById(0x1020108);input.requestFocus();input.setText("navigation");});
        boolean matched=false;
        String lastStatus="";
        for(int i=0;i<60;i++){
            SystemClock.sleep(250);String[] status={""};
            runOnMainSync(()->status[0]=((android.widget.TextView)activity.findViewById(0x1020109)).getText().toString());
            lastStatus=status[0];if("1/1".equals(lastStatus)){matched=true;break;}
        }
        if(!matched)throw new Exception("Find in page did not report match; status="+lastStatus);
        // Close search via its actual visible button; keyboard may consume system Back.
        tapToolbar(0x102010a);
        tapMenuItem("Добавить в закладки");
        tapMenuItem("Закладки");tapText("Rowser next");
        awaitValue("document.title","\"Rowser next\"");
        tapMenuItem("История");sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK);waitForIdleSync();
        chromeAcceptance();
        imageAcceptance();
        performanceAcceptance();
        speedAcceptance();
        localPassed=true;
        System.out.println("ROWSER_LOCAL_PASS js css storage link back forward form tabs long-press background find chrome images performance");
    }
    // The test process exits at finish(); collect evidence while WebView is alive.
    private void capture(){
        if(activity==null)return;
        try{
            for(String cmd:new String[]{"screencap -p /data/local/tmp/rowser-probe.png","sh -c 'dumpsys meminfo org.rowser.compat > /data/local/tmp/rowser-probe-mem.txt'"}){
                try(android.os.ParcelFileDescriptor fd=getUiAutomation().executeShellCommand(cmd);
                    java.io.InputStream in=new java.io.FileInputStream(fd.getFileDescriptor())){
                    byte[] buf=new byte[512];while(in.read(buf)!=-1){}
                }
            }
        }catch(Exception e){System.out.println("ROWSER_CAPTURE "+e);}
    }
    @Override public void onStart(){
        Bundle out=new Bundle();
        try{
            android.accessibilityservice.AccessibilityServiceInfo info=getUiAutomation().getServiceInfo();
            info.flags|=android.accessibilityservice.AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS;
            getUiAutomation().setServiceInfo(info);
            Intent i=new Intent();i.setClassName("org.rowser.compat","org.rowser.compat.MainActivity");i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            android.content.SharedPreferences prefs=getTargetContext().getSharedPreferences("MainActivity",android.content.Context.MODE_PRIVATE);
            // On the isolated CI emulator, exercise actual factory defaults.
            prefs.edit().remove("home_url").remove("search_engine").remove("startup_mode").remove("restore_session")
                .remove("compact_tabs").remove("express_shortcuts").putBoolean("swipe_reveal",false)
                .putBoolean("reuse_tabs",false).putBoolean("native_history",false).commit();
            long start=SystemClock.elapsedRealtime();
            activity=startActivitySync(i);waitForIdleSync();
            awaitVisible(0x102010c);
            long elapsed=SystemClock.elapsedRealtime()-start;
            java.lang.reflect.Field initialized=activity.getClass().getDeclaredField("webEngineInitialized");initialized.setAccessible(true);
            boolean[] cold={false};
            runOnMainSync(()->{
                try{cold[0]=!initialized.getBoolean(activity)&&activity.findViewById(0x1020103)==null&&activity.findViewById(0x1020108)==null;}
                catch(IllegalAccessException e){throw new AssertionError(e);}
            });
            if(!cold[0])throw new Exception("Express startup eagerly initialized web engine or find UI");
            startupReport="ROWSER_STARTUP_PASS native express only, activity_visible_ms="+elapsed;System.out.println(startupReport);
            java.lang.reflect.Field home=activity.getClass().getDeclaredField("homeUrl");home.setAccessible(true);
            java.lang.reflect.Field engine=activity.getClass().getDeclaredField("searchEngine");engine.setAccessible(true);
            java.lang.reflect.Field startup=activity.getClass().getDeclaredField("startupMode");startup.setAccessible(true);
            java.lang.reflect.Field strip=activity.getClass().getDeclaredField("compactTabsEnabled");strip.setAccessible(true);
            java.lang.reflect.Field shortcuts=activity.getClass().getDeclaredField("shortcuts");shortcuts.setAccessible(true);
            java.lang.reflect.Method compact=activity.getClass().getDeclaredMethod("setCompactTabs",boolean.class);compact.setAccessible(true);
            Class<?> widgets=Class.forName("org.rowser.compat.RustyWidgets",true,activity.getClassLoader());
            java.lang.reflect.Method defaults=widgets.getDeclaredMethod("defaultShortcuts");defaults.setAccessible(true);
            runOnMainSync(()->{try{
                if(!"rowser://start".equals(home.get(activity))||engine.getInt(activity)!=1||startup.getInt(activity)!=1||!strip.getBoolean(activity))
                    throw new AssertionError("Release defaults incorrect");
                View bar=activity.findViewById(0x1020110);
                if(bar==null||bar.getVisibility()!=View.GONE)throw new AssertionError("Single-tab strip visible");
                JSONArray rows=(JSONArray)shortcuts.get(activity),widgetRows=(JSONArray)defaults.invoke(null);
                String[] names={"Google","YouTube","Яндекс","Steam"};
                String[] urls={"https://www.google.com/","https://www.youtube.com/","https://ya.ru/","https://store.steampowered.com/"};
                if(rows.length()!=4||widgetRows.length()!=4)throw new AssertionError("Default shortcut count");
                for(int index=0;index<4;index++)for(JSONArray data:new JSONArray[]{rows,widgetRows}){
                    JSONObject row=data.getJSONObject(index);
                    if(!names[index].equals(row.getString("title"))||!urls[index].equals(row.getString("url")))throw new AssertionError("Default shortcut mismatch");
                }
                java.util.ArrayList<View> matches=new java.util.ArrayList<>();
                activity.findViewById(0x102010c).findViewsWithText(matches,"Экспресс-панель",View.FIND_VIEWS_WITH_TEXT);
                for(View v:matches)if(v instanceof android.widget.TextView&&"Экспресс-панель".contentEquals(((android.widget.TextView)v).getText()))
                    throw new AssertionError("Express subtitle retained");
                // Other regression cases keep the previous deterministic strip configuration.
                compact.invoke(activity,false);
            }catch(Exception e){throw new AssertionError(e);}});
            extraReport+="ROWSER_RELEASE_DEFAULTS_PASS home=express search=yandex startup=home strip=auto shortcuts=4 subtitle=removed\n";
            prefs.edit().putInt("startup_mode",0).apply();
            runOnMainSync(()->{
                EditText search=activity.findViewById(0x102010d);
                if(search==null||search.hasFocus())throw new AssertionError("Express field missing or focused on cold start");
                if(!"Rusty".contentEquals(activity.getApplicationInfo().loadLabel(activity.getPackageManager())))throw new AssertionError("Launcher name");
                if(activity.getApplicationInfo().icon==0)throw new AssertionError("Launcher icon missing");
                search.requestFocus();search.setText(FIXTURE+"next.html");
                activity.findViewById(0x102010e).performClick();
            });
            awaitVisible(0x1020103);
            runOnMainSync(()->web=activity.findViewById(0x1020103));
            awaitValue("document.title","\"Rowser next\"");
            runOnMainSync(()->{
                try{
                    java.lang.reflect.Method command=activity.getClass().getDeclaredMethod("command",String.class,int.class,String.class);command.setAccessible(true);
                    java.lang.reflect.Method apply=activity.getClass().getDeclaredMethod("apply",JSONObject.class,boolean.class);apply.setAccessible(true);
                    apply.invoke(activity,command.invoke(activity,"express",0,""),true);
                    EditText field=activity.findViewById(0x102010d);field.requestFocus();field.setText(FIXTURE+"next.html?express=ime");
                    field.onEditorAction(android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH);
                }catch(Exception e){throw new AssertionError(e);}
            });
            awaitVisible(0x1020103);runOnMainSync(()->web=activity.findViewById(0x1020103));
            awaitValue("location.href",JSONObject.quote(FIXTURE+"next.html?express=ime"));
            System.out.println("ROWSER_EXPRESS_SEARCH_PASS native input button IME launcher branding");
            cacheAcceptance();
            siteCacheAcceptance();
            sameOriginAcceptance();
            smartMemoryAcceptance();
            scrollAcceptance();
            comfortAcceptance();
            comfortTwoAcceptance();
            compactLimitAcceptance();
            widgetsAcceptance();
            nativeTurboAcceptance();
            adBlockAcceptance();
            settingsAcceptance();
            energyAcceptance();
            localAcceptance();
            for(String[] pair:new String[][]{{"rust programming language","rust-lang.org"},{"Википедия","wikipedia.org"}}){
                navigate(pair[0]);JSONObject result=waitFor(pair[1],true);
                android.net.Uri searchUri=android.net.Uri.parse(result.optString("url"));
                if(!"14".equals(searchUri.getQueryParameter("udm")))
                    throw new Exception("Google Web search filter not retained: "+searchUri);
                System.out.println("ROWSER_DEVICE Google query="+pair[0]+" result="+result.optString("destination"));
                String needle=JSONObject.quote(result.getString("anchor"));
                String expression="Array.from(document.querySelectorAll('a[href]')).find(x=>{let r=x.getBoundingClientRect();return x.href==="+needle+"&&r.width>0&&r.height>0})";
                tapElement(expression);
                JSONObject followed=waitFor(pair[1],false);
                System.out.println("ROWSER_DEVICE followed="+followed.optString("url"));
            }
            capture();out.putString("stream","\n"+startupReport+"\n"+cacheReport+"\n"+extraReport+energyReport+"\n"+performanceReport+"\nROWSER_LOCAL_PASS\nROWSER_DEVICE_PASS\n");finish(Activity.RESULT_OK,out);
        }catch(GoogleBlocked e){
            capture();out.putString("stream","\n"+startupReport+"\n"+cacheReport+"\n"+extraReport+energyReport+"\n"+performanceReport+"\n"+(localPassed?"ROWSER_LOCAL_PASS\n":"")+"ROWSER_GOOGLE_BLOCKED: "+e.getMessage()+"\n");finish(Activity.RESULT_CANCELED,out);
        }catch(Throwable e){
            String h="";try{if(web!=null)h=history();}catch(Throwable ignored){}
            capture();out.putString("stream","\n"+startupReport+"\n"+cacheReport+"\n"+extraReport+energyReport+"\n"+performanceReport+"\n"+(localPassed?"ROWSER_LOCAL_PASS\n":"")+"ROWSER_DEVICE_FAIL: "+e+"\nROWSER_HISTORY "+h+"\n");finish(Activity.RESULT_CANCELED,out);
        }
    }
}
