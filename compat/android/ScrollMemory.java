package org.rowser.compat;

import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

/** Small session-only LRU of scroll coordinates; never stores a WebView or DOM. */
final class ScrollMemory {
    static final int LIMIT=120;
    static final class Point {
        final int x,y;
        Point(int x,int y){this.x=Math.max(0,x);this.y=Math.max(0,y);}
    }
    private static final class Key {
        final int tab; final String url;
        Key(int tab,String url){this.tab=tab;this.url=url;}
        @Override public int hashCode(){return 31*tab+url.hashCode();}
        @Override public boolean equals(Object other){
            if(!(other instanceof Key))return false;
            Key k=(Key)other;return tab==k.tab&&url.equals(k.url);
        }
    }
    private final LinkedHashMap<Key,Point> entries=new LinkedHashMap<>(16,0.75f,true);
    void put(int tab,String url,int x,int y){
        if(url==null||url.length()>8192||url.isEmpty())return;
        Key key=new Key(tab,url);
        if(x==0&&y==0){entries.remove(key);return;}
        entries.put(key,new Point(x,y));
        while(entries.size()>LIMIT){Iterator<Key> it=entries.keySet().iterator();it.next();it.remove();}
    }
    Point get(int tab,String url){return url==null?null:entries.get(new Key(tab,url));}
    void retainTabs(Set<Integer> tabs){entries.keySet().removeIf(k->!tabs.contains(k.tab));}
    void clear(){entries.clear();}
    int size(){return entries.size();}
    public static void main(String[] args){
        ScrollMemory m=new ScrollMemory();
        m.put(1,"https://a.test/p",8,1234);
        m.put(2,"https://a.test/p",0,456);
        if(m.get(1,"https://a.test/p").y!=1234||m.get(2,"https://a.test/p").y!=456)throw new AssertionError("tab isolation");
        if(m.get(1,"https://a.test/q")!=null)throw new AssertionError("URL isolation");
        m.put(1,"https://a.test/p",0,0);
        if(m.get(1,"https://a.test/p")!=null)throw new AssertionError("top position must replace previous");
        m.clear();
        for(int i=0;i<LIMIT;i++)m.put(1,"https://a.test/"+i,0,i+1);
        m.get(1,"https://a.test/0");
        m.put(2,"https://a.test/new",0,20);
        if(m.size()!=LIMIT||m.get(1,"https://a.test/0")==null||m.get(1,"https://a.test/1")!=null)throw new AssertionError("LRU limit");
        m.retainTabs(java.util.Collections.singleton(2));
        if(m.size()!=1)throw new AssertionError("closed tab retained");
        m.clear();
        if(m.size()!=0)throw new AssertionError("clear");
        System.out.println("ScrollMemory tests passed");
    }
}
