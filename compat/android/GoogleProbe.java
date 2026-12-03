package org.rowser.compat.test;
import android.app.*;
import android.content.*;
import android.os.*;
import android.webkit.WebView;
import android.widget.EditText;
import java.util.concurrent.*;
import org.json.*;

public final class GoogleProbe extends Instrumentation{
    @Override public void onCreate(Bundle args){super.onCreate(args);start();}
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
        runOnMainSync(()->{
            EditText address=activity.findViewById(0x1020101);
            address.setText(input);activity.findViewById(0x1020102).performClick();
        });
    }
    // Search all anchors in the rendered document, not the first 500 links.
    // Accept only a real, visible (possibly below the fold) HTTPS anchor for the requested domain.
    private String findLinkScript(String expected){
        return "(function(){const want="+JSONObject.quote(expected)+";const a=document.querySelectorAll('a[href]');let match='',external=0,hidden=0;"+
          "const hosts=new Set();for(const link of a){try{let u=new URL(link.href,location.href);"+
          "if(u.hostname==='www.google.com'&&u.pathname==='/url'){const dest=u.searchParams.get('q')||u.searchParams.get('url');if(!dest)continue;u=new URL(dest);}"+
          "if(u.protocol!=='https:')continue;const host=u.hostname;if(!host.endsWith('.google.com')&&host!=='google.com'){external++;if(hosts.size<25)hosts.add(host);}"+
          "if(host!==want&&!host.endsWith('.'+want))continue;const r=link.getBoundingClientRect();const style=getComputedStyle(link);"+
          "if(r.width<=0||r.height<=0||style.visibility==='hidden'||style.display==='none'){hidden++;continue;}"+
          "if(!link.innerText.trim()&&!link.getAttribute('aria-label')&&!link.querySelector('img[alt]'))continue;match=u.href;break;"+
          "}catch(e){}}return JSON.stringify({url:location.href,title:document.title,ready:document.readyState,links:a.length,external:external,hosts:Array.from(hosts),hidden: hidden,destination:match,text:document.body?document.body.innerText.slice(0,700):''});})()";
    }
    private JSONObject waitFor(String expected,boolean search)throws Exception{
        long deadline=SystemClock.elapsedRealtime()+45000;
        JSONObject last=new JSONObject();int iteration=0;
        while(SystemClock.elapsedRealtime()<deadline){
            SystemClock.sleep(900);iteration++;
            try{
                last=json(findLinkScript(expected));
                android.net.Uri u=android.net.Uri.parse(last.optString("url"));String host=u.getHost();
                // Dynamic Google pages may have long-lived loading resources. Don't require readyState=complete.
                if(search){
                    if("www.google.com".equals(host)&&"/search".equals(u.getPath())&&!last.optString("destination").isEmpty())return last;
                    if("www.google.com".equals(host)&&"/search".equals(u.getPath())&&iteration%3==0){
                        evaluate("window.scrollBy(0,Math.max(300,innerHeight*0.85)); true;");
                    }
                }else if(host!=null&&(host.equals(expected)||host.endsWith("."+expected))
                        &&!last.optString("text").trim().isEmpty()&&!"loading".equals(last.optString("ready")))return last;
                if(iteration%5==0)System.out.println("ROWSER_DEVICE polling "+last);
            }catch(Exception e){if(iteration%5==0)System.out.println("ROWSER_DEVICE probe error "+e);}
        }
        throw new Exception("Expected "+expected+"; last DOM="+last);
    }
    @Override public void onStart(){
        Bundle out=new Bundle();
        try{
            Intent i=new Intent();i.setClassName("org.rowser.compat","org.rowser.compat.MainActivity");i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            activity=startActivitySync(i);waitForIdleSync();
            runOnMainSync(()->web=activity.findViewById(0x1020103));
            if(web==null)throw new Exception("WebView missing");
            runOnMainSync(()->web.loadDataWithBaseURL("https://rowser-test.invalid/","<html><body><p id='r'>old</p><script>document.getElementById('r').textContent=[1,2,3].map(x=>x*2).join(',');</script></body></html>","text/html","UTF-8",null));
            boolean ok=false;
            for(int n=0;n<15;n++){SystemClock.sleep(400);if("\"2,4,6\"".equals(evaluate("document.getElementById('r')?.textContent"))){ok=true;break;}}
            if(!ok)throw new Exception("Local WebView JavaScript test failed");
            System.out.println("ROWSER_DEVICE local_js=PASS");
            for(String[] pair:new String[][]{{"rust programming language","rust-lang.org"},{"Википедия","wikipedia.org"}}){
                navigate(pair[0]);JSONObject result=waitFor(pair[1],true);
                System.out.println("ROWSER_DEVICE Google query="+pair[0]+" result="+result.optString("destination"));
                String needle=JSONObject.quote(result.getString("destination"));
                String clicked=evaluate("(function(){let d="+needle+";let a=Array.from(document.querySelectorAll('a[href]')).find(x=>{try{let u=new URL(x.href);if(u.hostname==='www.google.com'&&u.pathname==='/url'){let q=u.searchParams.get('q')||u.searchParams.get('url');if(q)u=new URL(q);}let r=x.getBoundingClientRect();return u.href===d&&r.width>0&&r.height>0;}catch(e){return false}});if(!a)return false;a.scrollIntoView({block:'center'});a.click();return true;})()");
                if(!"true".equals(clicked))throw new Exception("Result link missing during click");
                JSONObject followed=waitFor(pair[1],false);
                System.out.println("ROWSER_DEVICE followed="+followed.optString("url"));
            }
            out.putString("stream","\nROWSER_DEVICE_PASS\n");finish(Activity.RESULT_OK,out);
        }catch(Throwable e){out.putString("stream","\nROWSER_DEVICE_FAIL: "+e+"\n");finish(Activity.RESULT_CANCELED,out);}
    }
}
