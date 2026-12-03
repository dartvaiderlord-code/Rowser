package org.rowser.compat;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import java.io.*;
import java.security.MessageDigest;
import java.util.*;

final class QuickPreview {
    private static final long AGE=7L*24*60*60*1000, MAX=512*1024;
    private static final int COUNT=6;
    private static File dir(Context c){return new File(c.getCacheDir(),"quick-preview");}
    private static File file(Context c,String key){
        try{
            byte[] hash=MessageDigest.getInstance("SHA-256").digest(key.getBytes("UTF-8"));
            StringBuilder name=new StringBuilder();for(byte b:hash)name.append(String.format(Locale.ROOT,"%02x",b&255));
            return new File(dir(c),name+".jpg");
        }catch(Exception e){throw new IllegalStateException(e);}
    }
    static synchronized Bitmap read(Context c,String key){
        File f=file(c,key);long age=System.currentTimeMillis()-f.lastModified();
        if(!f.isFile()||age<0||age>AGE||f.length()>MAX){f.delete();return null;}
        BitmapFactory.Options o=new BitmapFactory.Options();o.inJustDecodeBounds=true;BitmapFactory.decodeFile(f.getPath(),o);
        if(o.outWidth<1||o.outWidth>480||o.outHeight<1||o.outHeight>960){f.delete();return null;}
        return BitmapFactory.decodeFile(f.getPath());
    }
    static synchronized void write(Context c,String key,Bitmap image){
        File d=dir(c);if(!d.isDirectory()&&!d.mkdirs())return;
        File f=file(c,key),tmp=new File(d,f.getName()+".tmp");
        try{
            try(FileOutputStream out=new FileOutputStream(tmp)){if(!image.compress(Bitmap.CompressFormat.JPEG,75,out))return;}
            if(tmp.length()<=MAX&&tmp.length()>0)tmp.renameTo(f);
        }catch(IOException ignored){}finally{tmp.delete();}
        File[] files=d.listFiles(x->x.isFile()&&x.getName().endsWith(".jpg"));if(files==null)return;
        Arrays.sort(files,(a,b)->Long.compare(b.lastModified(),a.lastModified()));
        long now=System.currentTimeMillis();
        for(int i=0;i<files.length;i++){long age=now-files[i].lastModified();if(i>=COUNT||age<0||age>AGE)files[i].delete();}
    }
    static synchronized void remove(Context c,String key){file(c,key).delete();}
    static synchronized void clear(Context c){File[] files=dir(c).listFiles();if(files!=null)for(File f:files)if(f.isFile())f.delete();}
}
