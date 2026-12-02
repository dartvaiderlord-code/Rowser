//! Bounded, origin-scoped Web Storage. No I/O in the interpreter.
//! A transaction holds two short-lived locks, always local then session.
use std::{collections::HashMap,sync::{Arc,Mutex,MutexGuard}};
pub const AREA_LIMIT:usize=32768;
pub const ORIGIN_LIMIT:usize=32;
pub const KEY_LIMIT:usize=64;
pub type SharedBank=Arc<Mutex<Bank>>;
pub type Entries=Vec<(String,String)>;

#[derive(Clone,Default,PartialEq,Eq)]
pub struct Area(Arc<Entries>);
impl Area{
    pub fn from_entries(entries:Entries)->Option<Self>{
        let mut a=Self::default();
        for (k,v) in entries{if a.get(&k).is_some(){return None}a.set(k,v).ok()?;}
        Some(a)
    }
    pub fn entries(&self)->&Entries{&self.0}
    pub fn len(&self)->usize{self.0.len()}
    pub fn get(&self,k:&str)->Option<&str>{self.0.iter().find(|(key,_)|key==k).map(|(_,v)|v.as_str())}
    pub fn key(&self,index:usize)->Option<&str>{self.0.get(index).map(|(k,_)|k.as_str())}
    pub fn set(&mut self,key:String,value:String)->Result<(),String>{
        if key.len()>512||value.len()>8192{return Err("storage key or value limit".into())}
        let existing=self.0.iter().position(|(k,_)|k==&key);
        if existing.is_none()&&self.len()>=KEY_LIMIT{return Err("storage key count limit".into())}
        let size=self.0.iter().filter(|(k,_)|k!=&key).map(|(k,v)|k.len()+v.len()).sum::<usize>()+key.len()+value.len();
        if size>AREA_LIMIT{return Err("storage quota exceeded".into())}
        if let Some(i)=existing{if self.0[i].1==value{return Ok(())}Arc::make_mut(&mut self.0)[i].1=value;}
        else{Arc::make_mut(&mut self.0).push((key,value));}Ok(())
    }
    pub fn remove(&mut self,key:&str){if let Some(i)=self.0.iter().position(|(k,_)|k==key){Arc::make_mut(&mut self.0).remove(i);}}
    pub fn clear(&mut self){if !self.0.is_empty(){*self=Self::default();}}
}
#[derive(Default)]
pub struct Bank{areas:HashMap<String,Area>,revision:u64}
impl Bank{
    pub fn revision(&self)->u64{self.revision}
    pub fn snapshot(&self)->HashMap<String,Area>{self.areas.clone()}
    pub fn get(&self,origin:&str)->Area{self.areas.get(origin).cloned().unwrap_or_default()}
    fn check(&self,origin:&str,area:&Area)->Result<(),String>{
        if origin.len()>1024{return Err("storage origin limit".into())}
        if area.len()>0&&!self.areas.contains_key(origin)&&self.areas.len()>=ORIGIN_LIMIT{return Err("storage origin quota".into())}
        Ok(())
    }
    pub fn put(&mut self,origin:&str,area:Area)->Result<(),String>{
        self.check(origin,&area)?;
        if self.get(origin)==area{return Ok(())}
        if area.len()==0{self.areas.remove(origin);}else{self.areas.insert(origin.into(),area);}
        self.revision=self.revision.wrapping_add(1);Ok(())
    }
    pub fn clear(&mut self){if !self.areas.is_empty(){self.areas.clear();self.revision=self.revision.wrapping_add(1);}}
}
#[derive(Clone)]
pub struct Context{pub origin:String,pub local:SharedBank,pub session:SharedBank}
impl Context{
    pub fn lock(&self)->Result<Transaction<'_>,String>{
        if Arc::ptr_eq(&self.local,&self.session){return Err("storage banks must be separate".into())}
        let local=self.local.lock().map_err(|_|"local storage unavailable")?;
        let session=self.session.lock().map_err(|_|"session storage unavailable")?;
        Ok(Transaction{origin:&self.origin,local,session})
    }
}
pub struct Transaction<'a>{origin:&'a str,local:MutexGuard<'a,Bank>,session:MutexGuard<'a,Bank>}
impl Transaction<'_>{
    pub fn snapshot(&self)->[Area;2]{[self.local.get(self.origin),self.session.get(self.origin)]}
    pub fn commit(&mut self,areas:&[Area;2])->Result<(),String>{
        self.local.check(self.origin,&areas[0])?;self.session.check(self.origin,&areas[1])?;
        self.local.put(self.origin,areas[0].clone())?;self.session.put(self.origin,areas[1].clone())?;Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn ordered_quota_and_copy_on_write(){
        let mut a=Area::default();a.set("b".into(),"1".into()).unwrap();a.set("a".into(),"2".into()).unwrap();
        let old=a.clone();a.set("b".into(),"3".into()).unwrap();
        assert_eq!(a.key(0),Some("b"));assert_eq!(old.get("b"),Some("1"));
        a.remove("b");a.set("b".into(),"4".into()).unwrap();assert_eq!(a.key(0),Some("a"));
        assert!(a.set("big".into(),"x".repeat(8193)).is_err());assert_eq!(a.len(),2);
        let mut bank=Bank::default();bank.put("https://a.test",a.clone()).unwrap();let rev=bank.revision();
        bank.put("https://a.test",a).unwrap();assert_eq!(bank.revision(),rev);
        assert_eq!(bank.get("https://b.test").len(),0);
    }
}
