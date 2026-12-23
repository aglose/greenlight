package com.java;
import android.app.Activity;
import android.content.*;
public class JOver extends Activity {
  @Override public MutableContextWrapper getBaseContext() { return null; }
  @Override public MutableContextWrapper getApplicationContext() { return null; }
  public class Application extends MutableContextWrapper { public Application() { super(null); } }
}
