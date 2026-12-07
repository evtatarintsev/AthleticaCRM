@service
namespace Demo;

enum Status {
  Active,
  Inactive: "inactive",
}

union Id {
  string,
  int32,
}

union Amount {
  float64,
  int64,
  boolean,
}

model Item {
  id: Id;
  status: Status;
}
